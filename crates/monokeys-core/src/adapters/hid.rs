use super::vial::{PACKET_SIZE, Packet, Transport};
use crate::domain::port::{DeviceError, UsbIdentity};
use hidapi::{HidApi, HidDevice};
use std::{
    sync::{
        LazyLock, Mutex, PoisonError,
        mpsc::{Sender, channel},
    },
    thread,
};

const RAW_HID_USAGE_PAGE: u16 = 0xFF60;
const RAW_HID_USAGE: u16 = 0x61;
const VIAL_SERIAL_MAGIC: &str = "vial:f64c2b3c";
const TIMEOUT_MS: i32 = 1000;

pub struct HidTransport {
    device: HidDevice,
    identity: UsbIdentity,
}

type Answer = Sender<Result<HidTransport, DeviceError>>;

static SEARCHER: LazyLock<Mutex<Sender<Answer>>> = LazyLock::new(|| {
    let (requests, waiting) = channel::<Answer>();
    thread::spawn(move || {
        for answer in waiting {
            answer.send(HidTransport::search()).ok();
        }
    });
    Mutex::new(requests)
});

impl HidTransport {
    pub fn connect() -> Result<Self, DeviceError> {
        let (answer, found) = channel();
        SEARCHER
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .send(answer)
            .map_err(|_| DeviceError::NotFound)?;
        found.recv().unwrap_or(Err(DeviceError::NotFound))
    }

    fn search() -> Result<Self, DeviceError> {
        let api = HidApi::new().map_err(|error| DeviceError::Open(error.to_string()))?;
        let candidate = api
            .device_list()
            .find(|device| {
                device.usage_page() == RAW_HID_USAGE_PAGE
                    && device.usage() == RAW_HID_USAGE
                    && device
                        .serial_number()
                        .is_some_and(|serial| serial.contains(VIAL_SERIAL_MAGIC))
            })
            .ok_or(DeviceError::NotFound)?;
        let device = candidate
            .open_device(&api)
            .map_err(|error| DeviceError::Open(error.to_string()))?;
        let identity = UsbIdentity {
            vendor: candidate.vendor_id(),
            product: candidate.product_id(),
            release: candidate.release_number(),
            manufacturer: candidate
                .manufacturer_string()
                .unwrap_or_default()
                .to_owned(),
        };
        Ok(Self { device, identity })
    }
}

impl Transport for HidTransport {
    fn identity(&self) -> Option<UsbIdentity> {
        Some(self.identity.clone())
    }

    fn exchange(&mut self, request: &Packet) -> Result<Packet, DeviceError> {
        let mut stale = [0; PACKET_SIZE];
        while self
            .device
            .read_timeout(&mut stale, 0)
            .map_err(|_| DeviceError::Disconnected)?
            > 0
        {}
        let mut report = [0; PACKET_SIZE + 1];
        report[1..].copy_from_slice(request);
        self.device
            .write(&report)
            .map_err(|_| DeviceError::Disconnected)?;
        let mut response = [0; PACKET_SIZE];
        match self.device.read_timeout(&mut response, TIMEOUT_MS) {
            Ok(PACKET_SIZE) => Ok(response),
            _ => Err(DeviceError::Disconnected),
        }
    }
}
