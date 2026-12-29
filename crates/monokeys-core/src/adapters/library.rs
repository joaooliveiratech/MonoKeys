use crate::domain::port::{AnimationLibrary, LibraryFile, LibraryShelf, MediaError};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, OpenOptions},
    io::{self, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    process::Command,
};

const BUILT_IN_FOLDER: &str = "Built-in";
const CONVERTED_FOLDER: &str = "Converted";
const HIDDEN_FILE: &str = ".hidden.json";
const REMOVED_FILE: &str = ".removed.json";
const NAMES_FILE: &str = ".names.json";
const MAX_FILES: usize = 200;
const EXTENSIONS: [&str; 6] = ["gif", "png", "apng", "webp", "jpg", "jpeg"];

pub type BuiltIn = (&'static str, &'static [u8]);

pub type Discard = fn(&Path) -> io::Result<()>;

pub struct FolderLibrary {
    discard: Discard,
    folder: PathBuf,
    built_in: &'static [BuiltIn],
}

impl FolderLibrary {
    pub fn new(folder: PathBuf, built_in: &'static [BuiltIn]) -> Self {
        Self {
            discard: move_to_trash,
            folder,
            built_in,
        }
    }

    pub fn discarding_with(self, discard: Discard) -> Self {
        Self { discard, ..self }
    }

    fn names_in(&self, file: &str) -> BTreeSet<String> {
        fs::read(self.folder.join(file))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    fn save_names(&self, file: &str, names: &BTreeSet<String>) -> Result<(), MediaError> {
        let content = serde_json::to_vec_pretty(names).map_err(io::Error::from)?;
        Ok(write_private(&self.folder.join(file), &content)?)
    }

    fn custom_names(&self) -> BTreeMap<String, String> {
        fs::read(self.folder.join(NAMES_FILE))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    fn save_custom_names(&self, names: &BTreeMap<String, String>) -> Result<(), MediaError> {
        let content = serde_json::to_vec_pretty(names).map_err(io::Error::from)?;
        Ok(write_private(&self.folder.join(NAMES_FILE), &content)?)
    }

    fn hidden(&self) -> BTreeSet<String> {
        self.names_in(HIDDEN_FILE)
    }

    fn kept_built_in(&self) -> impl Iterator<Item = &'static BuiltIn> {
        let removed = self.names_in(REMOVED_FILE);
        self.built_in
            .iter()
            .filter(move |(name, _)| !removed.contains(*name))
    }

    fn key(&self, path: &Path) -> Option<String> {
        let inside = path.strip_prefix(&self.folder).ok()?;
        Some(inside.to_string_lossy().into_owned())
    }

    pub fn default_folder() -> PathBuf {
        dirs::data_dir()
            .unwrap_or_else(std::env::temp_dir)
            .join("MonoKeys")
            .join("library")
    }

    fn built_in_path(&self, name: &str) -> PathBuf {
        self.folder.join(BUILT_IN_FOLDER).join(name)
    }

    fn converted_folder(&self) -> PathBuf {
        self.folder.join(CONVERTED_FOLDER)
    }

    fn scan_dir(&self, dir: &Path) -> Result<Vec<PathBuf>, MediaError> {
        if !dir.exists() {
            return Ok(Vec::new());
        }
        let mut files: Vec<PathBuf> = fs::read_dir(dir)?
            .filter_map(|entry| Some(entry.ok()?.path()))
            .filter(|path| is_animation(path))
            .collect();
        files.sort_by_key(|path| path.to_string_lossy().to_lowercase());
        files.truncate(MAX_FILES);
        Ok(files)
    }
}

fn sanitize_name(raw: &str) -> String {
    raw.chars()
        .filter(|c| !matches!(c, '/' | '\\' | ':' | '\0') && !c.is_control())
        .collect::<String>()
        .trim()
        .trim_matches('.')
        .to_owned()
}

fn stem_of(path: &Path) -> String {
    path.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

pub(super) fn move_to_trash(path: &Path) -> io::Result<()> {
    let output = Command::new("/usr/bin/trash").arg(path).output()?;
    if output.status.success() {
        return Ok(());
    }
    let reason = String::from_utf8_lossy(&output.stderr);
    Err(io::Error::other(reason.trim().to_owned()))
}

fn is_animation(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| EXTENSIONS.contains(&extension.to_lowercase().as_str()))
        && fs::symlink_metadata(path).is_ok_and(|details| details.is_file())
}

fn write_private(path: &Path, content: &[u8]) -> io::Result<()> {
    let partial = path.with_extension("partial");
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&partial)?;
    file.write_all(content)?;
    fs::rename(partial, path)
}

impl AnimationLibrary for FolderLibrary {
    fn folder(&self) -> &Path {
        &self.folder
    }

    fn prepare(&self) -> Result<(), MediaError> {
        let built_in = self.folder.join(BUILT_IN_FOLDER);
        let converted = self.converted_folder();
        for directory in [&self.folder, &built_in, &converted] {
            fs::create_dir_all(directory)?;
            fs::set_permissions(directory, fs::Permissions::from_mode(0o700))?;
        }
        for (name, content) in self.kept_built_in() {
            let path = self.built_in_path(name);
            if fs::read(&path).ok().as_deref() != Some(*content) {
                write_private(&path, content)?;
            }
        }
        Ok(())
    }

    fn list(&self) -> Result<Vec<LibraryFile>, MediaError> {
        let hidden = self.hidden();
        let custom_names = self.custom_names();
        let is_hidden = |path: &Path| self.key(path).is_some_and(|key| hidden.contains(&key));
        let display_name = |path: &Path| {
            self.key(path)
                .and_then(|key| custom_names.get(&key).cloned())
                .unwrap_or_else(|| stem_of(path))
        };

        let converted = self
            .scan_dir(&self.converted_folder())?
            .into_iter()
            .map(|path| LibraryFile {
                name: display_name(&path),
                hidden: is_hidden(&path),
                path,
                shelf: LibraryShelf::Converted,
            });
        let own = self
            .scan_dir(&self.folder)?
            .into_iter()
            .map(|path| LibraryFile {
                name: display_name(&path),
                hidden: is_hidden(&path),
                path,
                shelf: LibraryShelf::Own,
            });
        let built_in = self.kept_built_in().map(|(name, _)| {
            let path = self.built_in_path(name);
            LibraryFile {
                name: display_name(&path),
                hidden: is_hidden(&path),
                path,
                shelf: LibraryShelf::BuiltIn,
            }
        });
        Ok(converted.chain(own).chain(built_in).collect())
    }

    fn starters(&self) -> Vec<PathBuf> {
        self.kept_built_in()
            .take(2)
            .map(|(name, _)| self.built_in_path(name))
            .collect()
    }

    fn set_hidden(&self, path: &Path, hide: bool) -> Result<(), MediaError> {
        let Some(key) = self.key(path) else {
            return Ok(());
        };
        let mut hidden = self.hidden();
        if hide {
            hidden.insert(key);
        } else {
            hidden.remove(&key);
        }
        self.save_names(HIDDEN_FILE, &hidden)
    }

    fn rename(&self, path: &Path, name: &str) -> Result<(PathBuf, String), MediaError> {
        let clean = sanitize_name(name);
        if clean.is_empty() {
            return Err(io::Error::other("the name cannot be empty").into());
        }
        let built_in = self
            .kept_built_in()
            .find(|(file_name, _)| self.built_in_path(file_name) == path);
        let converted = path.parent() == Some(&self.converted_folder());
        let own = path.parent() == Some(&self.folder);
        if !(own || converted || built_in.is_some()) || !is_animation(path) {
            return Err(io::Error::other("only animations of the library can be renamed").into());
        }
        if built_in.is_some() {
            if let Some(key) = self.key(path) {
                let mut names = self.custom_names();
                if clean == stem_of(path) {
                    names.remove(&key);
                } else {
                    names.insert(key, clean.clone());
                }
                self.save_custom_names(&names)?;
            }
            return Ok((path.to_path_buf(), clean));
        }
        let extension = path
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("gif");
        let target = path.with_file_name(format!("{clean}.{extension}"));
        if target == path {
            return Ok((target, clean));
        }
        if target.exists() {
            return Err(io::Error::other("another animation already has this name").into());
        }
        let old_key = self.key(path);
        fs::rename(path, &target)?;
        if let (Some(old_key), Some(new_key)) = (old_key, self.key(&target)) {
            let mut hidden = self.hidden();
            if hidden.remove(&old_key) {
                hidden.insert(new_key);
                self.save_names(HIDDEN_FILE, &hidden)?;
            }
        }
        Ok((target, clean))
    }

    fn save_converted(&self, name: &str, gif: &[u8]) -> Result<PathBuf, MediaError> {
        let converted = self.converted_folder();
        fs::create_dir_all(&converted)?;
        fs::set_permissions(&converted, fs::Permissions::from_mode(0o700))?;
        let base = sanitize_name(name);
        let base = if base.is_empty() {
            "Converted".to_owned()
        } else {
            base
        };
        let mut target = converted.join(format!("{base}.gif"));
        let mut suffix = 2u32;
        while target.exists() {
            target = converted.join(format!("{base} {suffix}.gif"));
            suffix += 1;
        }
        write_private(&target, gif)?;
        Ok(target)
    }

    fn remove(&self, path: &Path) -> Result<(), MediaError> {
        let built_in = self
            .kept_built_in()
            .find(|(name, _)| self.built_in_path(name) == path);
        let converted = path.parent() == Some(&self.converted_folder());
        let own = path.parent() == Some(&self.folder);
        if !(own || converted || built_in.is_some()) || !is_animation(path) {
            let reason = "only animations of the library can be removed";
            return Err(io::Error::other(reason).into());
        }
        (self.discard)(path)?;
        if let Some((name, _)) = built_in {
            let mut removed = self.names_in(REMOVED_FILE);
            removed.insert((*name).to_owned());
            self.save_names(REMOVED_FILE, &removed)?;
            if let Some(key) = self.key(path) {
                let mut names = self.custom_names();
                if names.remove(&key).is_some() {
                    self.save_custom_names(&names)?;
                }
            }
        }
        self.set_hidden(path, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BUILT_IN: &[BuiltIn] = &[("Cat.gif", b"cat"), ("Dog.gif", b"dog")];

    #[test]
    fn lists_converted_then_own_then_built_in() {
        let directory = tempfile::tempdir().unwrap();
        let library = FolderLibrary::new(directory.path().join("library"), BUILT_IN);
        library.prepare().unwrap();
        library.save_converted("Star", b"star").unwrap();
        for name in ["zebra.GIF", "Ant.webp", "notes.txt"] {
            fs::write(library.folder().join(name), "x").unwrap();
        }
        std::os::unix::fs::symlink("/etc/hosts", library.folder().join("link.gif")).unwrap();
        let names: Vec<_> = library
            .list()
            .unwrap()
            .into_iter()
            .map(|file| {
                let name = file
                    .path
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned();
                (name, file.shelf)
            })
            .collect();
        let expected = [
            ("Star.gif", LibraryShelf::Converted),
            ("Ant.webp", LibraryShelf::Own),
            ("zebra.GIF", LibraryShelf::Own),
            ("Cat.gif", LibraryShelf::BuiltIn),
            ("Dog.gif", LibraryShelf::BuiltIn),
        ];
        assert_eq!(
            names,
            expected.map(|(name, shelf)| (name.to_owned(), shelf))
        );
    }

    #[test]
    fn hides_renames_and_removes_only_animations_of_the_library() {
        let directory = tempfile::tempdir().unwrap();
        let library = FolderLibrary::new(directory.path().join("library"), BUILT_IN)
            .discarding_with(|path| fs::remove_file(path));
        library.prepare().unwrap();
        let own = library.folder().join("Mine.gif");
        fs::write(&own, "x").unwrap();
        let converted = library.save_converted("Vader", b"gif").unwrap();
        let cat = library.built_in_path("Cat.gif");

        // Rename converted file on disk
        let (renamed_conv, label) = library.rename(&converted, "Darth Vader").unwrap();
        assert_eq!(label, "Darth Vader");
        assert!(renamed_conv.exists() && !converted.exists());

        // Rename built-in animation (display name persisted in .names.json)
        let (same_path, custom_label) = library.rename(&cat, "Bongo").unwrap();
        assert_eq!(same_path, cat);
        assert_eq!(custom_label, "Bongo");
        let cat_item = library
            .list()
            .unwrap()
            .into_iter()
            .find(|item| item.path == cat)
            .unwrap();
        assert_eq!(cat_item.name, "Bongo");

        // Reject empty names
        assert!(library.rename(&own, "   /.. ").is_err());

        // Hide and remove checks
        let hidden = || {
            library
                .list()
                .unwrap()
                .iter()
                .map(|file| file.hidden)
                .collect::<Vec<_>>()
        };
        assert_eq!(hidden(), [false, false, false, false]);
        library.set_hidden(&own, true).unwrap();
        library.set_hidden(&cat, true).unwrap();
        assert_eq!(hidden(), [false, true, true, false]);
        library.set_hidden(&cat, false).unwrap();
        assert_eq!(hidden(), [false, true, false, false]);

        let outside = directory.path().join("Other.gif");
        fs::write(&outside, "x").unwrap();
        for refused in [&outside, &library.folder().join("../Other.gif")] {
            assert!(library.remove(refused).is_err());
            assert!(refused.exists());
        }
        library.remove(&own).unwrap();
        library.remove(&renamed_conv).unwrap();
        assert!(!own.exists() && !renamed_conv.exists());
        assert!(library.hidden().is_empty());

        library.set_hidden(&cat, true).unwrap();
        library.remove(&cat).unwrap();
        library.prepare().unwrap();
        assert!(!cat.exists() && library.hidden().is_empty());
        let left: Vec<_> = library.list().unwrap();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].path, library.built_in_path("Dog.gif"));
        assert_eq!(library.starters(), [library.built_in_path("Dog.gif")]);
    }

    #[test]
    fn missing_or_changed_built_in_files_come_back() {
        let directory = tempfile::tempdir().unwrap();
        let library = FolderLibrary::new(directory.path().join("library"), BUILT_IN);
        library.prepare().unwrap();
        fs::remove_file(library.built_in_path("Cat.gif")).unwrap();
        fs::write(library.built_in_path("Dog.gif"), "old").unwrap();
        library.prepare().unwrap();
        assert_eq!(fs::read(library.built_in_path("Cat.gif")).unwrap(), b"cat");
        assert_eq!(fs::read(library.built_in_path("Dog.gif")).unwrap(), b"dog");
        let mode = fs::metadata(library.built_in_path("Cat.gif")).unwrap();
        assert_eq!(mode.permissions().mode() & 0o777, 0o600);
    }
}
