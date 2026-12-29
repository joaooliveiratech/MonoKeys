use crate::domain::snapshot::{LayerLabel, Lighting};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::{self, OpenOptions},
    io::{self, Write},
    os::unix::fs::OpenOptionsExt,
    path::PathBuf,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    #[default]
    English,
    Portuguese,
    Spanish,
}

impl Language {
    pub const ALL: [Language; 3] = [Language::English, Language::Portuguese, Language::Spanish];

    pub fn title(self) -> &'static str {
        match self {
            Language::English => "English",
            Language::Portuguese => "Português",
            Language::Spanish => "Español",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub language: Language,
    pub looks: Vec<Lighting>,
    pub labels: BTreeMap<u64, Vec<LayerLabel>>,
}

pub struct PreferenceStore {
    path: PathBuf,
}

impl PreferenceStore {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn default_path() -> PathBuf {
        dirs::data_dir()
            .unwrap_or_else(std::env::temp_dir)
            .join("MonoKeys")
            .join("preferences.json")
    }

    pub fn load(&self) -> Preferences {
        fs::read(&self.path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, preferences: &Preferences) -> io::Result<()> {
        if let Some(folder) = self.path.parent() {
            fs::create_dir_all(folder)?;
        }
        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&self.path)?;
        file.write_all(&serde_json::to_vec_pretty(preferences)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_language_and_survives_a_damaged_file() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("new/preferences.json");
        let store = PreferenceStore::new(path.clone());
        assert_eq!(store.load().language, Language::English);
        let language = Language::Spanish;
        let looks = vec![Lighting {
            hue: 40,
            ..Lighting::default()
        }];
        let label = LayerLabel {
            name: "Base".into(),
            ..LayerLabel::default()
        };
        let labels = BTreeMap::from([(u64::MAX, vec![label])]);
        let wanted = Preferences {
            language,
            looks,
            labels,
        };
        store.save(&wanted).unwrap();
        assert_eq!(store.load(), wanted);
        fs::write(&path, "{\"language\": \"Spanish\"}").unwrap();
        assert_eq!(store.load().language, language);
        fs::write(path, "{").unwrap();
        assert_eq!(store.load().language, Language::English);
    }
}
