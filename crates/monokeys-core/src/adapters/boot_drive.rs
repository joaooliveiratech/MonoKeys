use crate::domain::port::{BootDrives, BootError};
use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

const DESCRIPTION: &str = "INFO_UF2.TXT";
const BOARD: &str = "Board-ID: RPI-RP2";
const FIRMWARE_NAME: &str = "monokeys.uf2";
const POLL: Duration = Duration::from_millis(100);
const PATIENCE: Duration = Duration::from_secs(20);

pub struct MountedBootDrives {
    volumes: PathBuf,
    patience: Duration,
}

impl Default for MountedBootDrives {
    fn default() -> Self {
        Self {
            volumes: PathBuf::from("/Volumes"),
            patience: PATIENCE,
        }
    }
}

fn is_boot_drive(path: &Path) -> bool {
    fs::read_to_string(path.join(DESCRIPTION))
        .is_ok_and(|text| text.lines().any(|line| line.trim() == BOARD))
}

fn copy(path: &Path, firmware: &[u8]) -> io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(firmware)?;
    file.sync_all()
}

impl BootDrives for MountedBootDrives {
    fn find(&self) -> Result<Option<PathBuf>, BootError> {
        let mut drives = fs::read_dir(&self.volumes)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                path.file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with("RPI-RP2"))
            })
            .filter(|path| is_boot_drive(path));
        let first = drives.next();
        match drives.next() {
            Some(_) => Err(BootError::Ambiguous),
            None => Ok(first),
        }
    }

    fn install(&self, drive: &Path, firmware: &[u8]) -> Result<(), BootError> {
        if self.find()?.as_deref() != Some(drive) {
            return Err(BootError::Refused("it was disconnected".into()));
        }
        let copied = copy(&drive.join(FIRMWARE_NAME), firmware);
        let started = Instant::now();
        while is_boot_drive(drive) {
            if started.elapsed() >= self.patience {
                return Err(match copied {
                    Err(error) => BootError::Refused(error.to_string()),
                    Ok(()) => BootError::StillWaiting,
                });
            }
            thread::sleep(POLL);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drives(folder: &Path) -> MountedBootDrives {
        MountedBootDrives {
            volumes: folder.to_path_buf(),
            patience: Duration::from_millis(400),
        }
    }

    fn plug(folder: &Path, name: &str, board: &str) -> PathBuf {
        let drive = folder.join(name);
        fs::create_dir(&drive).unwrap();
        let text = format!("UF2 Bootloader v3.0\r\nModel: Raspberry Pi RP2\r\n{board}\r\n");
        fs::write(drive.join(DESCRIPTION), text).unwrap();
        drive
    }

    #[test]
    fn finds_only_a_controller_in_boot_mode() {
        let folder = tempfile::tempdir().unwrap();
        fs::create_dir(folder.path().join("RPI-RP2")).unwrap();
        plug(folder.path(), "Backup", BOARD);
        plug(folder.path(), "RPI-RP2 2", "Board-ID: RP2350");
        assert_eq!(drives(folder.path()).find().unwrap(), None);
        let drive = plug(folder.path(), "RPI-RP2 1", BOARD);
        assert_eq!(drives(folder.path()).find().unwrap(), Some(drive));
        plug(folder.path(), "RPI-RP2 3", BOARD);
        assert!(matches!(
            drives(folder.path()).find(),
            Err(BootError::Ambiguous)
        ));
    }

    #[test]
    fn waits_for_the_controller_to_restart() {
        let folder = tempfile::tempdir().unwrap();
        let drive = plug(folder.path(), "RPI-RP2", BOARD);
        let controller = thread::spawn({
            let drive = drive.clone();
            move || {
                let file = drive.join(FIRMWARE_NAME);
                while fs::read(&file).map_or(0, |bytes| bytes.len()) < 4 {
                    thread::sleep(Duration::from_millis(5));
                }
                let received = fs::read(&file).unwrap();
                fs::remove_dir_all(&drive).unwrap();
                received
            }
        });
        drives(folder.path()).install(&drive, b"test").unwrap();
        assert_eq!(controller.join().unwrap(), b"test");
    }

    #[test]
    fn reports_a_controller_that_stays_in_boot_mode() {
        let folder = tempfile::tempdir().unwrap();
        let drive = plug(folder.path(), "RPI-RP2", BOARD);
        assert!(matches!(
            drives(folder.path()).install(&drive, b"test"),
            Err(BootError::StillWaiting)
        ));
        fs::remove_dir_all(&drive).unwrap();
        assert!(matches!(
            drives(folder.path()).install(&drive, b"test"),
            Err(BootError::Refused(_))
        ));
        assert!(!drive.exists());
    }
}
