use crate::domain::{
    port::{BackupError, BackupStore},
    snapshot::Snapshot,
};
use chrono::NaiveDateTime;
use serde::{Serialize, de::DeserializeOwned};
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
};

const MAX_BACKUP_SIZE: u64 = 8 * 1024 * 1024;

pub struct FileBackupStore {
    directory: PathBuf,
}

impl FileBackupStore {
    pub fn new(directory: PathBuf) -> Self {
        Self { directory }
    }

    pub fn default_directory() -> PathBuf {
        dirs::data_dir()
            .unwrap_or_else(std::env::temp_dir)
            .join("MonoKeys")
            .join("backups")
    }
}

impl BackupStore for FileBackupStore {
    fn save_automatic(&self, uid: u64, snapshot: &Snapshot) -> Result<PathBuf, BackupError> {
        fs::create_dir_all(&self.directory)?;
        fs::set_permissions(&self.directory, fs::Permissions::from_mode(0o700))?;
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S%.3f");
        let path = self.directory.join(format!("{uid:016x}-{stamp}.json"));
        write(&path, snapshot)?;
        Ok(path)
    }
}

pub fn list(directory: &Path, uid: u64) -> Vec<(NaiveDateTime, PathBuf)> {
    let prefix = format!("{uid:016x}-");
    let mut found: Vec<_> = fs::read_dir(directory)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let stamp = name.strip_prefix(&prefix)?.strip_suffix(".json")?;
            let taken = NaiveDateTime::parse_from_str(stamp, "%Y%m%d-%H%M%S%.f").ok()?;
            Some((taken, entry.path()))
        })
        .collect();
    found.sort_by(|(one, _), (other, _)| other.cmp(one));
    found
}

pub fn count(directory: &Path) -> usize {
    fs::read_dir(directory).map_or(0, |entries| {
        entries
            .flatten()
            .filter(|entry| entry.path().extension().is_some_and(|kind| kind == "json"))
            .count()
    })
}

pub fn write(path: &Path, snapshot: &Snapshot) -> Result<(), BackupError> {
    write_json(path, snapshot)
}

pub fn read(path: &Path) -> Result<Snapshot, BackupError> {
    read_json(path)
}

pub(super) fn write_json(path: &Path, content: &impl Serialize) -> Result<(), BackupError> {
    let json = serde_json::to_vec_pretty(content)?;
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(&json)?;
    file.sync_all()?;
    Ok(())
}

pub(super) fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T, BackupError> {
    if fs::metadata(path)?.len() > MAX_BACKUP_SIZE {
        return Err(io::Error::other("the file is too large").into());
    }
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{keycode::Keycode, macros::MacroAction};

    #[test]
    fn automatic_backups_are_private_and_readable() {
        let directory = tempfile::tempdir().unwrap();
        let store = FileBackupStore::new(directory.path().join("backups"));
        let snapshot = Snapshot {
            rows: 1,
            cols: 1,
            layers: vec![vec![Keycode(0x5221)]],
            macros: vec![vec![MacroAction::Text("hi".into()), MacroAction::Delay(20)]],
            ..Snapshot::default()
        };
        let path = store.save_automatic(0xAB, &snapshot).unwrap();
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(read(&path).unwrap(), snapshot);
        let folder = directory.path().join("backups");
        fs::write(folder.join("00000000000000ab-20200102-030405.678.json"), "").unwrap();
        fs::write(folder.join("00000000000000cd-20200102-030405.678.json"), "").unwrap();
        fs::write(folder.join("notes.json"), "").unwrap();
        let listed = list(&folder, 0xAB);
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0].1, path);
        assert_eq!(listed[1].0.to_string(), "2020-01-02 03:04:05.678");
        assert_eq!(count(&folder), 4);
        assert_eq!(count(&directory.path().join("missing")), 0);
    }

    #[test]
    fn huge_files_are_refused_before_reading() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("huge.json");
        fs::File::create(&path)
            .unwrap()
            .set_len(MAX_BACKUP_SIZE + 1)
            .unwrap();
        assert!(matches!(read(&path), Err(BackupError::Io(_))));
    }

    #[test]
    fn foreign_files_are_rejected() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("other.json");
        fs::write(&path, "{\"hello\": 1}").unwrap();
        assert!(matches!(read(&path), Err(BackupError::Format(_))));
    }
}
