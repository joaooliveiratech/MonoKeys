use crate::domain::{
    port::{MediaError, ScreenStore},
    screen::{Project, Side},
};
use std::{
    fs::{self, OpenOptions},
    io,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
};

const MAX_MEDIA_MEGABYTES: u64 = 512;
const PROJECT_FILE: &str = "project.json";

pub struct FileScreenStore {
    directory: PathBuf,
}

impl FileScreenStore {
    pub fn new(directory: PathBuf) -> Self {
        Self { directory }
    }

    pub fn default_directory() -> PathBuf {
        dirs::data_dir()
            .unwrap_or_else(std::env::temp_dir)
            .join("MonoKeys")
            .join("screens")
    }

    fn prepare(&self) -> io::Result<()> {
        fs::create_dir_all(&self.directory)?;
        fs::set_permissions(&self.directory, fs::Permissions::from_mode(0o700))
    }

    fn write(&self, name: &str, mut content: impl io::Read) -> io::Result<()> {
        self.prepare()?;
        let partial = self.directory.join(format!("{name}.partial"));
        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&partial)?;
        io::copy(&mut content, &mut file)?;
        file.sync_all()?;
        fs::rename(partial, self.directory.join(name))
    }
}

impl ScreenStore for FileScreenStore {
    fn load(&self) -> Result<Project, MediaError> {
        match fs::read(self.directory.join(PROJECT_FILE)) {
            Ok(json) => Ok(serde_json::from_slice::<Project>(&json)?.sanitized()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Project::default()),
            Err(error) => Err(error.into()),
        }
    }

    fn save(&self, project: &Project) -> Result<(), MediaError> {
        let json = serde_json::to_vec_pretty(project)?;
        Ok(self.write(PROJECT_FILE, json.as_slice())?)
    }

    fn keep_media(&self, side: Side, original: &Path) -> Result<String, MediaError> {
        let file = fs::File::open(original)?;
        if file.metadata()?.len() > MAX_MEDIA_MEGABYTES * 1024 * 1024 {
            return Err(MediaError::TooLarge(MAX_MEDIA_MEGABYTES));
        }
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S%.3f");
        let name = format!("{}-{stamp}.media", side.title().to_lowercase());
        self.write(&name, file)?;
        Ok(name)
    }

    fn media_path(&self, stored: &str) -> PathBuf {
        self.directory
            .join(Path::new(stored).file_name().unwrap_or_default())
    }

    fn forget_media(&self, stored: &str) -> Result<(), MediaError> {
        match fs::remove_file(self.media_path(stored)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error.into()),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::screen::Arrangement;

    #[test]
    fn projects_and_media_are_private_and_survive_a_restart() {
        let directory = tempfile::tempdir().unwrap();
        let original = directory.path().join("cat.gif");
        fs::write(&original, "picture").unwrap();
        let store = FileScreenStore::new(directory.path().join("screens"));
        assert_eq!(store.load().unwrap(), Project::default());

        let stored = store.keep_media(Side::Right, &original).unwrap();
        let kept = store.media_path(&stored);
        assert_eq!(fs::read_to_string(&kept).unwrap(), "picture");
        let project = Project {
            arrangement: Arrangement::Span,
            ..Project::default()
        };
        store.save(&project).unwrap();
        assert_eq!(store.load().unwrap(), project);
        for path in [kept.clone(), directory.path().join("screens/project.json")] {
            let mode = fs::metadata(path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }

        store.forget_media(&stored).unwrap();
        assert!(!kept.exists() && original.exists());
    }

    #[test]
    fn stored_names_cannot_leave_the_directory() {
        let store = FileScreenStore::new(PathBuf::from("/data/screens"));
        assert_eq!(
            store.media_path("../../etc/passwd"),
            PathBuf::from("/data/screens/passwd")
        );
    }
}
