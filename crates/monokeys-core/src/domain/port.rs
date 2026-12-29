use super::{
    keycode::Keycode,
    layout::Definition,
    screen::{Clip, Project, ScreenRequest, ScreenStatus, Side},
    snapshot::{Combo, KeyOverride, Lighting, Snapshot, TapDance},
};
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DeviceError {
    #[error("no Vial keyboard found")]
    NotFound,
    #[error("the keyboard was disconnected or stopped answering")]
    Disconnected,
    #[error("the keyboard sent an unexpected answer to {0}")]
    Protocol(&'static str),
    #[error("could not open the keyboard: {0}")]
    Open(String),
    #[error("the keyboard uses Vial protocol {0}, which is not supported")]
    Unsupported(u32),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsbIdentity {
    pub vendor: u16,
    pub product: u16,
    pub release: u16,
    pub manufacturer: String,
}

#[derive(Clone, Debug)]
pub struct DeviceInfo {
    pub usb: Option<UsbIdentity>,
    pub definition: Definition,
    pub uid: u64,
    pub vial_protocol: u32,
    pub via_protocol: u16,
    pub layers: u8,
    pub macro_count: u8,
    pub macro_capacity: u16,
    pub tap_dance_count: u8,
    pub combo_count: u8,
    pub key_override_count: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnlockStatus {
    pub unlocked: bool,
    pub in_progress: bool,
    pub keys: Vec<(u8, u8)>,
}

pub trait Keyboard: Send {
    fn info(&mut self) -> Result<DeviceInfo, DeviceError>;
    fn read_keymap(
        &mut self,
        layers: u8,
        rows: u8,
        cols: u8,
    ) -> Result<Vec<Vec<Keycode>>, DeviceError>;
    fn read_key(&mut self, layer: u8, row: u8, col: u8) -> Result<Keycode, DeviceError>;
    fn write_key(&mut self, layer: u8, row: u8, col: u8, code: Keycode) -> Result<(), DeviceError>;
    fn read_encoder(&mut self, layer: u8, index: u8) -> Result<[Keycode; 2], DeviceError>;
    fn write_encoder(
        &mut self,
        layer: u8,
        index: u8,
        clockwise: bool,
        code: Keycode,
    ) -> Result<(), DeviceError>;
    fn read_macros(&mut self, capacity: u16) -> Result<Vec<u8>, DeviceError>;
    fn write_macros(&mut self, offset: u16, bytes: &[u8]) -> Result<(), DeviceError>;
    fn read_tap_dance(&mut self, index: u8) -> Result<TapDance, DeviceError>;
    fn write_tap_dance(&mut self, index: u8, value: &TapDance) -> Result<(), DeviceError>;
    fn read_combo(&mut self, index: u8) -> Result<Combo, DeviceError>;
    fn write_combo(&mut self, index: u8, value: &Combo) -> Result<(), DeviceError>;
    fn read_key_override(&mut self, index: u8) -> Result<KeyOverride, DeviceError> {
        let _ = index;
        Ok(KeyOverride::default())
    }
    fn write_key_override(&mut self, index: u8, value: &KeyOverride) -> Result<(), DeviceError> {
        let _ = (index, value);
        Ok(())
    }
    fn read_lighting(&mut self) -> Result<Lighting, DeviceError>;
    fn preview_lighting(&mut self, value: &Lighting) -> Result<(), DeviceError>;
    fn save_lighting(&mut self) -> Result<(), DeviceError>;
    fn read_setting(&mut self, id: u16, width: usize) -> Result<Option<u16>, DeviceError>;
    fn write_setting(&mut self, id: u16, width: usize, value: u16) -> Result<(), DeviceError>;
    fn unlock_status(&mut self) -> Result<UnlockStatus, DeviceError>;
    fn start_unlock(&mut self) -> Result<(), DeviceError>;
    fn poll_unlock(&mut self) -> Result<UnlockProgress, DeviceError>;
    fn lock(&mut self) -> Result<(), DeviceError>;
    fn pressed_keys(&mut self, rows: u8, cols: u8) -> Result<Vec<(u8, u8)>, DeviceError>;
    fn screen(
        &mut self,
        side: Side,
        request: ScreenRequest,
    ) -> Result<Option<ScreenStatus>, DeviceError>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnlockProgress {
    pub unlocked: bool,
    pub remaining: u8,
}

#[derive(Debug, Error)]
pub enum BackupError {
    #[error("could not access the backup: {0}")]
    Io(#[from] std::io::Error),
    #[error("the file is not a MonoKeys backup: {0}")]
    Format(#[from] serde_json::Error),
}

#[derive(Debug, Error)]
pub enum BootError {
    #[error("more than one controller is waiting. Leave only one connected")]
    Ambiguous,
    #[error("the controller did not accept the firmware: {0}")]
    Refused(String),
    #[error("the controller did not restart after the copy")]
    StillWaiting,
}

pub trait BootDrives: Send + Sync {
    fn find(&self) -> Result<Option<PathBuf>, BootError>;
    fn install(&self, drive: &Path, firmware: &[u8]) -> Result<(), BootError>;
}

pub trait BackupStore: Send {
    fn save_automatic(&self, uid: u64, snapshot: &Snapshot) -> Result<PathBuf, BackupError>;
}

#[derive(Debug, Error)]
pub enum MediaError {
    #[error("could not read the file: {0}")]
    Io(#[from] std::io::Error),
    #[error("this file is not a picture or video that MonoKeys can open: {0}")]
    Unreadable(String),
    #[error("videos need ffmpeg. Install it with: brew install ffmpeg")]
    MissingFfmpeg,
    #[error("the file is larger than {0} MB")]
    TooLarge(u64),
    #[error("the saved screens could not be read: {0}")]
    Format(#[from] serde_json::Error),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibraryShelf {
    Converted,
    Own,
    BuiltIn,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LibraryFile {
    pub name: String,
    pub path: PathBuf,
    pub shelf: LibraryShelf,
    pub hidden: bool,
}

pub trait MediaDecoder: Send + Sync {
    fn decode(&self, path: &Path) -> Result<Clip, MediaError>;
}

pub trait ScreenStore: Send + Sync {
    fn load(&self) -> Result<Project, MediaError>;
    fn save(&self, project: &Project) -> Result<(), MediaError>;
    fn keep_media(&self, side: Side, original: &Path) -> Result<String, MediaError>;
    fn media_path(&self, stored: &str) -> PathBuf;
    fn forget_media(&self, stored: &str) -> Result<(), MediaError>;
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum WebError {
    #[error("GifCities did not answer. Check the connection and try again")]
    Unreachable,
}

pub trait GifSearch: Send + Sync {
    fn search(&self, theme: &str, page: usize) -> Result<Vec<String>, WebError>;
    fn fetch(&self, ids: &[String], folder: &Path) -> Vec<PathBuf>;
}

pub trait AnimationLibrary: Send + Sync {
    fn folder(&self) -> &Path;
    fn prepare(&self) -> Result<(), MediaError>;
    fn list(&self) -> Result<Vec<LibraryFile>, MediaError>;
    fn starters(&self) -> Vec<PathBuf>;
    fn set_hidden(&self, path: &Path, hidden: bool) -> Result<(), MediaError>;
    fn rename(&self, path: &Path, name: &str) -> Result<(PathBuf, String), MediaError>;
    fn save_converted(&self, name: &str, gif: &[u8]) -> Result<PathBuf, MediaError>;
    fn remove(&self, path: &Path) -> Result<(), MediaError>;
}
