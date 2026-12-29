use super::broadcast::{self, Broadcast, BroadcastError};
use crate::domain::{
    caption::{ScreenSettings, Text},
    macros::{self, MacroError},
    port::{
        BackupError, BackupStore, DeviceError, DeviceInfo, Keyboard, UnlockProgress, UnlockStatus,
    },
    screen::{ScreenRequest, ScreenResult, ScreenStatus, Side},
    snapshot::{Change, LayerLabel, Lighting, SETTINGS, Snapshot},
};
use std::path::PathBuf;
use thiserror::Error;

const MACRO_BLOCK: usize = 28;

#[derive(Debug, Error)]
pub enum SessionError {
    #[error(transparent)]
    Device(#[from] DeviceError),
    #[error(transparent)]
    Backup(#[from] BackupError),
    #[error(transparent)]
    Macro(#[from] MacroError),
    #[error(transparent)]
    Screens(#[from] BroadcastError),
    #[error("the keyboard is locked")]
    Locked,
    #[error("this backup belongs to a keyboard with a different layout")]
    IncompatibleLayout,
    #[error("the keyboard did not keep {0} of the changes")]
    NotApplied(usize),
}

pub struct Session {
    keyboard: Box<dyn Keyboard>,
    backups: Box<dyn BackupStore>,
    info: DeviceInfo,
    current: Snapshot,
}

pub struct Applied {
    pub snapshot: Snapshot,
    pub backup: PathBuf,
}

impl Session {
    pub fn open(
        mut keyboard: Box<dyn Keyboard>,
        backups: Box<dyn BackupStore>,
    ) -> Result<Self, SessionError> {
        let info = keyboard.info()?;
        let current = read_snapshot(keyboard.as_mut(), &info)?;
        Ok(Self {
            keyboard,
            backups,
            info,
            current,
        })
    }

    pub fn info(&self) -> &DeviceInfo {
        &self.info
    }

    pub fn current(&self) -> &Snapshot {
        &self.current
    }

    pub fn set_labels(&mut self, labels: Vec<LayerLabel>) {
        self.current.labels = labels;
    }

    fn read(&mut self) -> Result<Snapshot, DeviceError> {
        let mut snapshot = read_snapshot(self.keyboard.as_mut(), &self.info)?;
        snapshot.labels.clone_from(&self.current.labels);
        Ok(snapshot)
    }

    pub fn pressed_keys(&mut self) -> Result<Vec<(u8, u8)>, SessionError> {
        if !self.keyboard.unlock_status()?.unlocked {
            return Err(SessionError::Locked);
        }
        let definition = &self.info.definition;
        Ok(self
            .keyboard
            .pressed_keys(definition.rows, definition.cols)?)
    }

    pub fn lock(&mut self) -> Result<(), SessionError> {
        Ok(self.keyboard.lock()?)
    }

    pub fn follow_layer(&mut self, layer: u8) -> Result<bool, SessionError> {
        let request = ScreenRequest::Follow { layer };
        let status = self.keyboard.screen(Side::Left, request)?;
        Ok(status.is_some_and(|status| status.result == ScreenResult::Done))
    }

    pub fn is_alive(&mut self) -> bool {
        self.keyboard.unlock_status().is_ok()
    }

    pub fn apply(&mut self, target: &Snapshot) -> Result<Applied, SessionError> {
        if !self.current.has_same_shape(target) {
            return Err(SessionError::IncompatibleLayout);
        }
        let capacity = self.info.macro_capacity as usize;
        macros::encode_all(&target.macros, capacity)?;
        let changes = self.current.changes_to(target);
        let needs_unlock = changes.iter().any(Change::requires_unlock);
        if needs_unlock && !self.keyboard.unlock_status()?.unlocked {
            return Err(SessionError::Locked);
        }
        let before = self.read()?;
        let backup = self.backups.save_automatic(self.info.uid, &before)?;
        let written = changes.iter().try_for_each(|change| self.write(change));
        if needs_unlock {
            let locked = self.keyboard.lock();
            written?;
            locked?;
        } else {
            written?;
        }
        self.current = self.read()?;
        self.current.labels.clone_from(&target.labels);
        let rejected = self
            .current
            .changes_to(target)
            .iter()
            .filter(|change| changes.contains(change))
            .count();
        match rejected {
            0 => Ok(Applied {
                snapshot: self.current.clone(),
                backup,
            }),
            rejected => Err(SessionError::NotApplied(rejected)),
        }
    }

    pub fn preview_lighting(&mut self, lighting: &Lighting) -> Result<Lighting, SessionError> {
        self.keyboard.preview_lighting(lighting)?;
        Ok(self.keyboard.read_lighting()?)
    }

    pub fn back_up(&mut self) -> Result<Snapshot, SessionError> {
        self.current = self.read()?;
        self.backups.save_automatic(self.info.uid, &self.current)?;
        Ok(self.current.clone())
    }

    pub fn screens(&mut self) -> [Option<ScreenStatus>; 2] {
        Side::ALL.map(|side| {
            let status = self.keyboard.screen(side, ScreenRequest::Info).ok()??;
            (status.result != ScreenResult::Unreachable).then_some(status)
        })
    }

    pub fn check_connected_half(&mut self) -> Result<(), SessionError> {
        Ok(broadcast::check_half(self.keyboard.as_mut(), Side::Left)?)
    }

    pub fn check_both_halves(&mut self) -> Result<(), SessionError> {
        for side in Side::ALL {
            broadcast::check_half(self.keyboard.as_mut(), side)?;
        }
        Ok(())
    }

    pub fn check_screens(&mut self, settings: &[ScreenSettings; 2]) -> Result<(), SessionError> {
        broadcast::check(self.keyboard.as_mut(), settings)?;
        Ok(())
    }

    pub fn send_screens(
        &mut self,
        broadcast: &Broadcast,
        progress: impl FnMut(f32),
    ) -> Result<(), SessionError> {
        Ok(broadcast::send(
            self.keyboard.as_mut(),
            broadcast,
            progress,
        )?)
    }

    pub fn send_screen_values(&mut self, values: &[Text]) -> Result<(), SessionError> {
        Ok(broadcast::send_values(self.keyboard.as_mut(), values)?)
    }

    pub fn unlock_status(&mut self) -> Result<UnlockStatus, SessionError> {
        Ok(self.keyboard.unlock_status()?)
    }

    pub fn start_unlock(&mut self) -> Result<(), SessionError> {
        Ok(self.keyboard.start_unlock()?)
    }

    pub fn poll_unlock(&mut self) -> Result<UnlockProgress, SessionError> {
        Ok(self.keyboard.poll_unlock()?)
    }

    fn write(&mut self, change: &Change) -> Result<(), SessionError> {
        match change {
            Change::Key {
                layer,
                row,
                col,
                code,
            } => self.keyboard.write_key(*layer, *row, *col, *code)?,
            Change::Encoder {
                layer,
                index,
                clockwise,
                code,
            } => self
                .keyboard
                .write_encoder(*layer, *index, *clockwise, *code)?,
            Change::TapDance { index, value } => self.keyboard.write_tap_dance(*index, value)?,
            Change::Combo { index, value } => self.keyboard.write_combo(*index, value)?,
            Change::KeyOverride { index, value } => {
                self.keyboard.write_key_override(*index, value)?
            }
            Change::Setting { id, value } => {
                let width = SETTINGS
                    .iter()
                    .find(|spec| spec.id == *id)
                    .map_or(2, |spec| spec.kind.width());
                self.keyboard.write_setting(*id, width, *value)?;
            }
            Change::Macros(target) => self.write_macros(target)?,
            Change::Lighting(lighting) => {
                self.keyboard.preview_lighting(lighting)?;
                self.keyboard.save_lighting()?;
            }
        }
        Ok(())
    }

    fn write_macros(&mut self, target: &[macros::Macro]) -> Result<(), SessionError> {
        let capacity = self.info.macro_capacity;
        let wanted = macros::encode_all(target, capacity as usize)?;
        let stored = self.keyboard.read_macros(capacity)?;
        for (index, (from, to)) in stored
            .chunks(MACRO_BLOCK)
            .zip(wanted.chunks(MACRO_BLOCK))
            .enumerate()
        {
            if from != to {
                self.keyboard
                    .write_macros((index * MACRO_BLOCK) as u16, to)?;
            }
        }
        Ok(())
    }
}

fn read_snapshot(keyboard: &mut dyn Keyboard, info: &DeviceInfo) -> Result<Snapshot, DeviceError> {
    let (rows, cols) = (info.definition.rows, info.definition.cols);
    let mut settings = std::collections::BTreeMap::new();
    for spec in SETTINGS {
        if let Some(value) = keyboard.read_setting(spec.id, spec.kind.width())? {
            settings.insert(spec.id, value);
        }
    }
    let macro_bytes = keyboard.read_macros(info.macro_capacity)?;
    Ok(Snapshot {
        rows,
        cols,
        layers: keyboard.read_keymap(info.layers, rows, cols)?,
        encoders: (0..info.layers)
            .map(|layer| {
                (0..info.definition.encoder_count())
                    .map(|index| keyboard.read_encoder(layer, index))
                    .collect()
            })
            .collect::<Result<_, _>>()?,
        macros: macros::decode_all(&macro_bytes, info.macro_count as usize),
        tap_dances: (0..info.tap_dance_count)
            .map(|index| keyboard.read_tap_dance(index))
            .collect::<Result<_, _>>()?,
        combos: (0..info.combo_count)
            .map(|index| keyboard.read_combo(index))
            .collect::<Result<_, _>>()?,
        key_overrides: (0..info.key_override_count)
            .map(|index| keyboard.read_key_override(index))
            .collect::<Result<_, _>>()?,
        lighting: keyboard.read_lighting()?,
        settings,
        labels: Vec::new(),
    })
}

#[cfg(test)]
mod tests;
