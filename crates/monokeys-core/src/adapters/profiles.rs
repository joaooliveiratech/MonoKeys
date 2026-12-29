use super::{
    backup::{read_json, write_json},
    library::move_to_trash,
};
use crate::domain::{port::BackupError, screen::Project, snapshot::Snapshot};
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

pub const NAME_LENGTH: usize = 40;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    pub snapshot: Snapshot,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screens: Option<Project>,
}

#[derive(Clone)]
pub struct ProfileStore {
    directory: PathBuf,
    discard: fn(&Path) -> io::Result<()>,
}

impl ProfileStore {
    pub fn new(directory: PathBuf) -> Self {
        Self {
            directory,
            discard: move_to_trash,
        }
    }

    pub fn discarding_with(self, discard: fn(&Path) -> io::Result<()>) -> Self {
        Self { discard, ..self }
    }

    pub fn default_directory() -> PathBuf {
        dirs::data_dir()
            .unwrap_or_else(std::env::temp_dir)
            .join("MonoKeys")
            .join("profiles")
    }

    pub fn path_for(&self, name: &str) -> Option<PathBuf> {
        let safe: String = name
            .trim()
            .to_lowercase()
            .chars()
            .take(NAME_LENGTH)
            .map(|letter| {
                if letter.is_alphanumeric() || " -_".contains(letter) {
                    letter
                } else {
                    '_'
                }
            })
            .collect();
        (!safe.is_empty()).then(|| self.directory.join(format!("{safe}.json")))
    }

    pub fn save(&self, name: &str, snapshot: &Snapshot) -> Result<(), BackupError> {
        self.save_with_screens(name, snapshot, None)
    }

    pub fn save_with_screens(
        &self,
        name: &str,
        snapshot: &Snapshot,
        screens: Option<Project>,
    ) -> Result<(), BackupError> {
        let path = self
            .path_for(name)
            .ok_or_else(|| io::Error::other("the profile needs a name"))?;
        fs::create_dir_all(&self.directory)?;
        fs::set_permissions(&self.directory, fs::Permissions::from_mode(0o700))?;
        let profile = Profile {
            name: name.trim().chars().take(NAME_LENGTH).collect(),
            snapshot: snapshot.clone(),
            screens,
        };
        write_json(&path, &profile)
    }

    pub fn list(&self) -> Vec<(PathBuf, Profile)> {
        let mut found: Vec<_> = fs::read_dir(&self.directory)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|kind| kind == "json"))
            .filter_map(|path| Some((path.clone(), read_json(&path).ok()?)))
            .collect();
        found.sort_by_key(|(_, profile): &(_, Profile)| profile.name.to_lowercase());
        found
    }

    pub fn remove(&self, path: &Path) -> Result<(), BackupError> {
        if path.parent() != Some(&self.directory) {
            return Err(io::Error::other("this file is not a profile").into());
        }
        Ok((self.discard)(path)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profiles_are_private_listed_by_name_and_replaced() {
        let folder = tempfile::tempdir().unwrap();
        let store = ProfileStore::new(folder.path().join("profiles"))
            .discarding_with(|path| fs::remove_file(path));
        assert!(store.list().is_empty());
        let mut snapshot = Snapshot::default();
        store.save("Work", &snapshot).unwrap();
        store.save(" Games/../x ", &snapshot).unwrap();
        snapshot.rows = 3;
        store.save("work", &snapshot).unwrap();
        assert!(store.save("  ", &snapshot).is_err());
        let listed = store.list();
        let names: Vec<_> = listed.iter().map(|(_, one)| one.name.as_str()).collect();
        assert_eq!(names, ["Games/../x", "work"]);
        assert_eq!(listed[1].1.snapshot.rows, 3);
        let path = &listed[0].0;
        assert_eq!(path.parent().unwrap(), folder.path().join("profiles"));
        let mode = fs::metadata(path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        store.remove(path).unwrap();
        assert_eq!(store.list().len(), 1);
        assert!(store.remove(&folder.path().join("other.json")).is_err());
    }
}
