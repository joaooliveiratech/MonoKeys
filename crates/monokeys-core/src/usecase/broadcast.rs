use crate::domain::{
    caption::{ScreenSettings, Text},
    port::{DeviceError, Keyboard},
    screen::{Bitmap, CHUNK_BYTES, DEFAULT_SLEEP, ScreenRequest, ScreenResult, ScreenStatus, Side},
};
use std::{thread, time::Duration};
use thiserror::Error;

pub const LATEST: u8 = 6;
pub const FIRST_WITH_DISPLAY_OPTS: u8 = 6;
pub const FIRST_WITH_APPS: u8 = 5;
const FIRST_WITH_SLEEP: u8 = 4;
const FIRST_WITH_TEXT: u8 = 2;
const PAUSE: Duration = Duration::from_millis(5);
const PATIENCE: usize = 400;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum BroadcastError {
    #[error("the keyboard needs the MonoKeys firmware to receive animations")]
    Unsupported,
    #[error("the keyboard needs the newest MonoKeys firmware for these screen options")]
    Outdated,
    #[error("the {0} half is not answering. Both halves need the MonoKeys firmware")]
    Unreachable(&'static str),
    #[error("the {0} screen did not keep the animation. Send it again")]
    NotKept(&'static str),
    #[error("{0}")]
    Device(String),
}

impl From<DeviceError> for BroadcastError {
    fn from(error: DeviceError) -> Self {
        Self::Device(error.to_string())
    }
}

fn name(side: Side) -> &'static str {
    match side {
        Side::Left => "left",
        Side::Right => "right",
    }
}

struct Link<'a> {
    keyboard: &'a mut dyn Keyboard,
    side: Side,
}

impl Link<'_> {
    fn ask(&mut self, request: ScreenRequest) -> Result<ScreenStatus, BroadcastError> {
        self.keyboard
            .screen(self.side, request)?
            .ok_or(BroadcastError::Unsupported)
    }

    fn settled(&mut self, request: ScreenRequest) -> Result<ScreenStatus, BroadcastError> {
        let mut last = ScreenResult::Unreachable;
        for _ in 0..PATIENCE {
            let status = self.ask(request)?;
            last = status.result;
            if !matches!(last, ScreenResult::Busy | ScreenResult::Unreachable) {
                return Ok(status);
            }
            thread::sleep(PAUSE);
        }
        match last {
            ScreenResult::Busy => Err(BroadcastError::NotKept(name(self.side))),
            _ => Err(BroadcastError::Unreachable(name(self.side))),
        }
    }

    fn run(
        &mut self,
        request: ScreenRequest,
        finished: impl Fn(&ScreenStatus) -> bool,
    ) -> Result<(), BroadcastError> {
        for _ in 0..PATIENCE {
            let started = self.ask(request)?.result;
            let status = self.settled(ScreenRequest::Info)?;
            if finished(&status) && status.result == ScreenResult::Done {
                return Ok(());
            }
            if started != ScreenResult::Unreachable {
                break;
            }
        }
        Err(BroadcastError::NotKept(name(self.side)))
    }

    fn fill_buffer(
        &mut self,
        content: &[u8],
        previous: Option<&[u8]>,
    ) -> Result<(), BroadcastError> {
        for (chunk, bytes) in content.chunks(CHUNK_BYTES).enumerate() {
            let start = chunk * CHUNK_BYTES;
            if previous.is_some_and(|previous| &previous[start..start + bytes.len()] == bytes) {
                continue;
            }
            let mut padded = [0; CHUNK_BYTES];
            padded[..bytes.len()].copy_from_slice(bytes);
            let request = ScreenRequest::Chunk {
                index: chunk as u8,
                bytes: padded,
            };
            if self.settled(request)?.result != ScreenResult::Done {
                return Err(BroadcastError::NotKept(name(self.side)));
            }
        }
        Ok(())
    }

    fn configure(&mut self, settings: &ScreenSettings, version: u8) -> Result<(), BroadcastError> {
        let bytes = settings.bytes(version);
        let checksum = checksum(bytes.iter());
        self.fill_buffer(&bytes, None)?;
        self.run(ScreenRequest::Settings { checksum }, |status| {
            status.checksum == checksum
        })
    }

    fn already_plays(&mut self, frames: &[Vec<u8>], rate: u8) -> Result<bool, BroadcastError> {
        let status = self.settled(ScreenRequest::Animation)?;
        Ok(status.result == ScreenResult::Done
            && usize::from(status.frames) == frames.len()
            && status.rate == rate
            && status.checksum == checksum(frames.iter().flatten()))
    }

    fn upload(
        &mut self,
        frames: &[Vec<u8>],
        rate: u8,
        mut sent: impl FnMut(),
    ) -> Result<(), BroadcastError> {
        let count = frames.len() as u16;
        let begin = ScreenRequest::Begin {
            frames: count,
            rate,
        };
        self.run(begin, |status| {
            status.expected == count && status.expected_rate == rate && status.received == 0
        })?;
        let mut previous: Option<&Vec<u8>> = None;
        for (index, frame) in (0_u16..).zip(frames) {
            self.fill_buffer(frame, previous.map(Vec::as_slice))?;
            self.run(ScreenRequest::Store { index }, |status| {
                status.received == index + 1
            })?;
            previous = Some(frame);
            sent();
        }
        let finish = ScreenRequest::Finish {
            checksum: checksum(frames.iter().flatten()),
        };
        self.run(finish, |status| {
            status.frames == count && status.rate == rate
        })
    }
}

fn checksum<'a>(bytes: impl Iterator<Item = &'a u8>) -> u32 {
    !bytes.fold(u32::MAX, |value, byte| {
        (0..8).fold(value ^ u32::from(*byte), |value, _| {
            (value >> 1) ^ (0xEDB8_8320 & (value & 1).wrapping_neg())
        })
    })
}

pub struct Broadcast<'a> {
    pub animations: &'a [Vec<Bitmap>; 2],
    pub rate: u8,
    pub settings: &'a [ScreenSettings; 2],
}

pub fn version(keyboard: &mut dyn Keyboard, side: Side) -> Result<u8, BroadcastError> {
    let mut link = Link { keyboard, side };
    Ok(link.settled(ScreenRequest::Info)?.version)
}

pub fn check_half(keyboard: &mut dyn Keyboard, side: Side) -> Result<(), BroadcastError> {
    match version(keyboard, side)? {
        LATEST.. => Ok(()),
        _ => Err(BroadcastError::Unsupported),
    }
}

pub fn check(
    keyboard: &mut dyn Keyboard,
    settings: &[ScreenSettings; 2],
) -> Result<u8, BroadcastError> {
    let mut oldest = u8::MAX;
    for side in Side::ALL {
        oldest = oldest.min(version(keyboard, side)?);
    }
    match oldest {
        0 => Err(BroadcastError::Unsupported),
        FIRST_WITH_DISPLAY_OPTS.. => Ok(oldest),
        _ if settings.iter().any(ScreenSettings::uses_display_options) => {
            Err(BroadcastError::Outdated)
        }
        FIRST_WITH_SLEEP.. => Ok(oldest),
        _ if settings
            .iter()
            .any(|settings| settings.sleep_seconds != DEFAULT_SLEEP) =>
        {
            Err(BroadcastError::Outdated)
        }
        FIRST_WITH_TEXT.. => Ok(oldest),
        _ if settings.iter().all(ScreenSettings::is_plain) => Ok(oldest),
        _ => Err(BroadcastError::Outdated),
    }
}

pub fn send(
    keyboard: &mut dyn Keyboard,
    broadcast: &Broadcast,
    mut progress: impl FnMut(f32),
) -> Result<(), BroadcastError> {
    let oldest = check(keyboard, broadcast.settings)?;
    let total: usize = broadcast.animations.iter().map(Vec::len).sum();
    let mut sent = 0;
    for side in Side::ALL {
        let frames: Vec<_> = broadcast.animations[side.index()]
            .iter()
            .map(Bitmap::pages)
            .collect();
        let mut link = Link {
            keyboard: &mut *keyboard,
            side,
        };
        if frames.is_empty() {
            link.run(ScreenRequest::Erase, |status| status.frames == 0)?;
        } else if oldest >= FIRST_WITH_SLEEP && link.already_plays(&frames, broadcast.rate)? {
            sent += frames.len();
            progress(sent as f32 / total as f32);
        } else {
            link.upload(&frames, broadcast.rate, || {
                sent += 1;
                progress(sent as f32 / total as f32);
            })?;
        }
        if oldest >= FIRST_WITH_TEXT {
            link.configure(&broadcast.settings[side.index()], oldest)?;
        }
    }
    Ok(())
}

pub fn send_values(keyboard: &mut dyn Keyboard, values: &[Text]) -> Result<(), BroadcastError> {
    for side in Side::ALL {
        if version(keyboard, side)? < FIRST_WITH_TEXT {
            return Err(BroadcastError::Outdated);
        }
        let mut link = Link {
            keyboard: &mut *keyboard,
            side,
        };
        for (slot, text) in (0..).zip(values) {
            link.settled(ScreenRequest::Value { slot, text: *text })?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksum_matches_the_standard_crc32() {
        assert_eq!(checksum(b"123456789".iter()), 0xCBF4_3926);
    }
}
