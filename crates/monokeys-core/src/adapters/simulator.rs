use super::vial::{PACKET_SIZE, Packet, Transport};
use crate::domain::port::{DeviceError, UsbIdentity};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

const DEFINITION: &[u8] = include_bytes!("../../tests/fixtures/sofle_definition.json.xz");
const LAYERS: usize = 4;
const ROWS: usize = 10;
const COLS: usize = 6;
const MACRO_CAPACITY: usize = 2867;
const ENTRIES: usize = 32;
const UNLOCK_POLLS: u8 = 50;
const BASE_LAYER: [u16; ROWS * COLS] = [
    0x29, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x35, 0x14, 0x1A, 0x08, 0x15, 0x17, 0x2B, 0x04, 0x16, 0x07,
    0x09, 0x0A, 0xE1, 0x1D, 0x1B, 0x06, 0x19, 0x05, 0xE0, 0xE2, 0xE3, 0x5221, 0x28, 0xA8, 0x2D,
    0x27, 0x26, 0x25, 0x24, 0x23, 0x2A, 0x13, 0x12, 0x0C, 0x18, 0x1C, 0x34, 0x33, 0x0F, 0x0E, 0x0D,
    0x0B, 0xE5, 0x38, 0x37, 0x36, 0x10, 0x11, 0x7820, 0x4A, 0x4D, 0x5222, 0x2C, 0x7820,
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SimulatedScreen {
    pub frames: Vec<Vec<u8>>,
    pub rate: u8,
    pub settings: Vec<u8>,
    pub values: [Vec<u8>; 8],
    settings_checksum: [u8; 4],
    animation_checksum: [u8; 4],
    incoming: Vec<u8>,
    upload: Vec<Vec<u8>>,
    expected: usize,
    upload_rate: u8,
}

pub struct Firmware {
    pub screens: Option<[SimulatedScreen; 2]>,
    pub halves_joined: bool,
    pub screens_version: u8,
    pub followed_layer: u8,
    pub pressed: Vec<(u8, u8)>,
    pub keymap: Vec<u16>,
    pub encoders: Vec<u16>,
    pub macros: Vec<u8>,
    pub tap_dances: Vec<[u8; 10]>,
    pub combos: Vec<[u8; 10]>,
    pub key_overrides: Vec<[u8; 10]>,
    pub lighting: BTreeMap<u8, [u8; 2]>,
    pub saved_lighting: BTreeMap<u8, [u8; 2]>,
    pub settings: BTreeMap<u16, u16>,
    pub unlocked: bool,
    pub unlocking: bool,
    pub holding_unlock_keys: bool,
    pub remaining: u8,
    pub connected: bool,
}

#[derive(Clone)]
pub struct Simulator(Arc<Mutex<Firmware>>);

impl Default for Simulator {
    fn default() -> Self {
        Self::with_layers(LAYERS)
    }
}

impl Simulator {
    pub fn with_layers(layers: usize) -> Self {
        let mut keymap = BASE_LAYER.to_vec();
        keymap.resize(layers * ROWS * COLS, 0x0001);
        let lighting = BTreeMap::from([
            (0x80, [120, 0]),
            (0x81, [10, 0]),
            (0x82, [90, 0]),
            (0x83, [190, 255]),
        ]);
        Self(Arc::new(Mutex::new(Firmware {
            screens: None,
            halves_joined: true,
            screens_version: 6,
            followed_layer: 0,
            pressed: Vec::new(),
            keymap,
            encoders: {
                let mut encoders = [0xA9, 0xAA, 0x7822, 0x7821].repeat(LAYERS);
                encoders.resize(layers * 4, 0x0001);
                encoders
            },
            macros: vec![0; MACRO_CAPACITY],
            tap_dances: vec![[0; 10]; ENTRIES],
            combos: vec![[0; 10]; ENTRIES],
            key_overrides: vec![[0, 0, 0, 0, 0xFF, 0xFF, 0, 0, 0, 0x07]; 16],
            saved_lighting: lighting.clone(),
            lighting,
            settings: BTreeMap::from([
                (2, 50),
                (3, 0),
                (4, 175),
                (6, 5000),
                (7, 200),
                (12, 10),
                (13, 30),
                (16, 8),
                (22, 0),
                (26, 0),
                (27, 0),
            ]),
            unlocked: false,
            unlocking: false,
            holding_unlock_keys: false,
            remaining: UNLOCK_POLLS,
            connected: true,
        })))
    }
}

impl Simulator {
    pub fn firmware(&self) -> MutexGuard<'_, Firmware> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Transport for Simulator {
    fn identity(&self) -> Option<UsbIdentity> {
        Some(UsbIdentity {
            vendor: 0xFC32,
            product: 0x0287,
            release: 0x0100,
            manufacturer: "JosefAdamcik".into(),
        })
    }

    fn exchange(&mut self, request: &Packet) -> Result<Packet, DeviceError> {
        let mut firmware = self.firmware();
        if !firmware.connected {
            return Err(DeviceError::Disconnected);
        }
        let mut message = *request;
        if message[0] == 0xFE {
            firmware.vial(&mut message);
        } else if !firmware.unlocking {
            firmware.via(&mut message);
        }
        Ok(message)
    }
}

impl Firmware {
    fn via(&mut self, message: &mut Packet) {
        let offset = usize::from(u16::from_be_bytes([message[1], message[2]]));
        let size = usize::from(message[3]);
        let key = (usize::from(message[1]) * ROWS + usize::from(message[2])) * COLS + size;
        match message[0] {
            0x01 => message[2] = 9,
            0x02 if message[1] == 3 && self.unlocked => {
                for (row, col) in &self.pressed {
                    message[2 + usize::from(*row)] |= 1 << col;
                }
            }
            0x02 => {}
            0x04 => message[4..6].copy_from_slice(&self.keymap[key].to_be_bytes()),
            0x05 => self.keymap[key] = u16::from_be_bytes([message[4], message[5]]),
            0x07 => {
                self.lighting.insert(message[1], [message[2], message[3]]);
            }
            0x08 => {
                let value = self.lighting[&message[1]];
                message[2..4].copy_from_slice(&value);
            }
            0x09 => self.saved_lighting = self.lighting.clone(),
            0x0C => message[1] = 16,
            0x0D => message[1..3].copy_from_slice(&(MACRO_CAPACITY as u16).to_be_bytes()),
            0x0E => message[4..4 + size].copy_from_slice(&self.macros[offset..offset + size]),
            0x0F if self.unlocked => {
                self.macros[offset..offset + size].copy_from_slice(&message[4..4 + size])
            }
            0x0F => {}
            0x11 => message[1] = (self.keymap.len() / ROWS / COLS) as u8,
            0x12 => {
                let bytes: Vec<u8> = self
                    .keymap
                    .iter()
                    .flat_map(|code| code.to_be_bytes())
                    .collect();
                message[4..4 + size].copy_from_slice(&bytes[offset..offset + size]);
            }
            0x40 => self.screen(message),
            _ => message[0] = 0xFF,
        }
    }

    fn screen(&mut self, message: &mut Packet) {
        let Some(screens) = self.screens.as_mut() else {
            message[0] = 0xFF;
            return;
        };
        if message[2] & 0x80 != 0 && !self.halves_joined {
            message[3] = 3;
            return;
        }
        if message[1] == 10 {
            let known = self.screens_version >= 5;
            if known {
                self.followed_layer = message[2];
            }
            message[3..5].copy_from_slice(&[if known { 0 } else { 2 }, self.screens_version]);
            return;
        }
        let screen = &mut screens[usize::from(message[2] >> 7)];
        let start = usize::from(message[2] & 0x7F) * 28;
        let number = usize::from(u16::from_le_bytes([message[3], message[4]]));
        screen.incoming.resize(512, 0);
        let mut result = 0;
        match message[1] {
            0 => {}
            1 => {
                let end = (start + 28).min(512);
                screen.incoming[start..end].copy_from_slice(&message[3..3 + end - start]);
            }
            3 => {
                screen.frames.clear();
                screen.upload.clear();
                (screen.expected, screen.upload_rate) = (number, message[5]);
            }
            4 if number == screen.upload.len() => screen.upload.push(screen.incoming.clone()),
            5 if screen.upload.len() == screen.expected => {
                screen.frames = std::mem::take(&mut screen.upload);
                screen.rate = screen.upload_rate;
                screen.animation_checksum.copy_from_slice(&message[6..10]);
                (screen.expected, screen.upload_rate) = (0, 0);
            }
            6 => screen.frames.clear(),
            7 if self.screens_version >= 2 => {
                let length = match self.screens_version {
                    2 => 101,
                    3 => 161,
                    4 | 5 => 163,
                    _ => 165,
                };
                screen.settings = screen.incoming[..length].to_vec();
                screen.settings_checksum.copy_from_slice(&message[6..10]);
            }
            8 if self.screens_version >= 2 && message[2] & 0x7F < 8 => {
                screen.values[usize::from(message[2] & 0x7F)] = message[3..8].to_vec();
            }
            9 if self.screens_version >= 4 => {}
            _ => result = 2,
        }
        let checksum = if message[1] == 9 {
            screen.animation_checksum
        } else {
            screen.settings_checksum
        };
        message[3..].fill(0);
        message[3..5].copy_from_slice(&[result, self.screens_version]);
        message[13..17].copy_from_slice(&checksum);
        message[5..7].copy_from_slice(&(screen.frames.len() as u16).to_le_bytes());
        message[7] = screen.rate;
        message[8..10].copy_from_slice(&(screen.upload.len() as u16).to_le_bytes());
        message[10..12].copy_from_slice(&(screen.expected as u16).to_le_bytes());
        message[12] = screen.upload_rate;
    }

    fn vial(&mut self, message: &mut Packet) {
        let setting = u16::from_le_bytes([message[2], message[3]]);
        let encoder = (usize::from(message[2]) * 2 + usize::from(message[3])) * 2;
        match message[1] {
            0x00 => {
                *message = [0; PACKET_SIZE];
                message[0] = 6;
                message[4..12].copy_from_slice(&[0x05, 0xCD, 0x9F, 0x8A, 0xF4, 0xDF, 0xDE, 0xB2]);
            }
            0x01 => message[..4].copy_from_slice(&(DEFINITION.len() as u32).to_le_bytes()),
            0x02 => {
                let page = DEFINITION
                    .chunks(PACKET_SIZE)
                    .nth(usize::from(setting))
                    .unwrap_or_default();
                message[..page.len()].copy_from_slice(page);
            }
            0x03 => {
                let codes = [self.encoders[encoder], self.encoders[encoder + 1]];
                message[..2].copy_from_slice(&codes[0].to_be_bytes());
                message[2..4].copy_from_slice(&codes[1].to_be_bytes());
            }
            0x04 => {
                self.encoders[encoder + usize::from(message[4])] =
                    u16::from_be_bytes([message[5], message[6]]);
            }
            0x05 => {
                *message = [0xFF; PACKET_SIZE];
                message[0] = self.unlocked.into();
                message[1] = self.unlocking.into();
                message[2..10].copy_from_slice(&[0, 0, 5, 0, 3, 0, 8, 0]);
            }
            0x06 => (self.unlocking, self.remaining) = (true, UNLOCK_POLLS),
            0x07 => {
                if self.unlocking && self.holding_unlock_keys {
                    self.remaining -= 1;
                    if self.remaining == 0 {
                        (self.unlocking, self.unlocked) = (false, true);
                    }
                } else {
                    self.remaining = UNLOCK_POLLS;
                }
                message[..3].copy_from_slice(&[
                    self.unlocked.into(),
                    self.unlocking.into(),
                    self.remaining,
                ]);
            }
            0x08 => self.unlocked = false,
            0x0A => match self.settings.get(&setting) {
                Some(value) => {
                    message[0] = 0;
                    message[1..3].copy_from_slice(&value.to_le_bytes());
                }
                None => message[0] = 0xFF,
            },
            0x0B => {
                self.settings
                    .insert(setting, u16::from_le_bytes([message[4], message[5]]));
                message[0] = 0;
            }
            0x0D => self.entry(message),
            _ => {}
        }
    }

    fn entry(&mut self, message: &mut Packet) {
        let index = usize::from(message[3]);
        match message[2] {
            0 => message[..3].copy_from_slice(&[ENTRIES as u8, ENTRIES as u8, 16]),
            1 => {
                message[0] = 0;
                message[1..11].copy_from_slice(&self.tap_dances[index]);
            }
            2 => {
                self.tap_dances[index].copy_from_slice(&message[4..14]);
                message[0] = 0;
            }
            3 => {
                message[0] = 0;
                message[1..11].copy_from_slice(&self.combos[index]);
            }
            4 => {
                self.combos[index].copy_from_slice(&message[4..14]);
                message[0] = 0;
            }
            5 => {
                message[0] = 0;
                message[1..11].copy_from_slice(&self.key_overrides[index]);
            }
            6 => {
                self.key_overrides[index].copy_from_slice(&message[4..14]);
                message[0] = 0;
            }
            _ => message[0] = 0xFF,
        }
    }
}
