use crate::domain::{
    port::{
        AnimationLibrary, GifSearch, LibraryShelf, MediaDecoder, MediaError, ScreenStore, WebError,
    },
    screen::{
        Bitmap, Clip, Look, MAX_FRAMES, Media, Picture, Project, SCREEN_HEIGHT, SCREEN_WIDTH, Side,
        draw,
    },
};
use image::{
    Delay, Frame, Rgba, RgbaImage,
    codecs::gif::{GifEncoder, Repeat},
};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

const STILL_POSITION: u32 = 3;
const GIF_TICK: u32 = 10;

pub type Clips = [Option<Arc<Clip>>; 2];

#[derive(Clone)]
pub struct LibraryItem {
    pub name: String,
    pub path: PathBuf,
    pub shelf: LibraryShelf,
    pub hidden: bool,
    pub spans_both_screens: bool,
    pub look: Look,
    pub still: Bitmap,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebGif {
    pub frames: Vec<(Bitmap, u32)>,
}

impl WebGif {
    pub fn at(&self, elapsed: u32) -> &Bitmap {
        let total: u32 = self.frames.iter().map(|(_, millis)| millis).sum();
        let mut left = elapsed % total.max(1);
        let shown = self.frames.iter().find(|(_, millis)| {
            let current = left < *millis;
            left = left.saturating_sub(*millis);
            current
        });
        &shown.unwrap_or(&self.frames[0]).0
    }
}

pub struct Studio {
    decoder: Box<dyn MediaDecoder>,
    store: Box<dyn ScreenStore>,
    library: Box<dyn AnimationLibrary>,
    web: Box<dyn GifSearch>,
}

impl Studio {
    pub fn new(
        decoder: Box<dyn MediaDecoder>,
        store: Box<dyn ScreenStore>,
        library: Box<dyn AnimationLibrary>,
        web: Box<dyn GifSearch>,
    ) -> Self {
        Self {
            decoder,
            store,
            library,
            web,
        }
    }

    pub fn open(&self) -> Result<(Project, Clips), MediaError> {
        let mut project = self.store.load()?;
        if !project.started {
            self.start(&mut project)?;
        }
        let clips = Side::ALL.map(|side| {
            let media = project.panels[side.index()].media.as_ref()?;
            let path = self.store.media_path(&media.stored);
            self.decoder.decode(&path).ok().map(Arc::new)
        });
        Ok((project, clips))
    }

    fn start(&self, project: &mut Project) -> Result<(), MediaError> {
        self.library.prepare()?;
        if project.panels.iter().all(|panel| panel.media.is_none()) {
            for (side, path) in Side::ALL.into_iter().zip(self.library.starters()) {
                let (media, clip) = self.import(side, &path)?;
                let panel = &mut project.panels[side.index()];
                panel.media = Some(media);
                panel.look = clip.framing(1);
            }
        }
        project.started = true;
        self.store.save(project)
    }

    pub fn library_folder(&self) -> &Path {
        self.library.folder()
    }

    pub fn browse(&self, screens: usize) -> Result<Vec<LibraryItem>, MediaError> {
        self.library.prepare()?;
        let items = self.library.list()?.into_iter().filter_map(|file| {
            let clip = self.decoder.decode(&file.path).ok()?;
            let look = clip.framing(screens);
            Some(LibraryItem {
                name: file.name,
                shelf: file.shelf,
                hidden: file.hidden,
                spans_both_screens: clip.spans_both_screens(),
                still: clip.preview(clip.millis() / STILL_POSITION, &look, screens)?,
                look,
                path: file.path,
            })
        });
        Ok(items.collect())
    }

    pub fn set_hidden(&self, item: &Path, hidden: bool) -> Result<(), MediaError> {
        self.library.set_hidden(item, hidden)
    }

    pub fn rename_in_library(
        &self,
        item: &Path,
        name: &str,
    ) -> Result<(PathBuf, String), MediaError> {
        self.library.rename(item, name)
    }

    pub fn convert_to_library(&self, source: &Path, screens: usize) -> Result<PathBuf, MediaError> {
        let clip = self.decoder.decode(source)?;
        let screens = screens.clamp(1, 2);
        let bytes = encode(&converted_frames(&clip, &clip.framing(screens), screens))?;
        let stem = source
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        self.library
            .save_converted(&converted_name(&stem, screens), &bytes)
    }

    pub fn search_web(&self, theme: &str, page: usize) -> Result<Vec<String>, WebError> {
        self.web.search(theme, page)
    }

    pub fn readable_from_web(
        &self,
        ids: &[String],
        screens: usize,
    ) -> Result<Vec<WebGif>, MediaError> {
        let folder = tempfile::Builder::new().prefix("monokeys-").tempdir()?;
        let gifs = self.web.fetch(ids, folder.path()).into_iter();
        let readable = gifs.filter_map(|path| {
            let clip = self.decoder.decode(&path).ok()?;
            let look = clip.readable_look(screens)?;
            Some(WebGif {
                frames: converted_frames(&clip, &look, screens),
            })
        });
        Ok(readable.collect())
    }

    pub fn keep_from_web(
        &self,
        gif: &WebGif,
        theme: &str,
        screens: usize,
    ) -> Result<PathBuf, MediaError> {
        let bytes = encode(&gif.frames)?;
        self.library
            .save_converted(&converted_name(theme, screens), &bytes)
    }

    pub fn remove_from_library(&self, item: &Path) -> Result<(), MediaError> {
        self.library.remove(item)
    }

    pub fn preview(&self, path: &Path) -> Result<Clip, MediaError> {
        self.decoder.decode(path)
    }

    pub fn import(&self, side: Side, path: &Path) -> Result<(Media, Arc<Clip>), MediaError> {
        let clip = Arc::new(self.decoder.decode(path)?);
        let media = Media {
            name: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            stored: self.store.keep_media(side, path)?,
        };
        Ok((media, clip))
    }

    pub fn save(&self, project: &Project) -> Result<(), MediaError> {
        self.store.save(project)
    }

    pub fn forget(&self, media: &Media) -> Result<(), MediaError> {
        self.store.forget_media(&media.stored)
    }
}

fn converted_name(name: &str, screens: usize) -> String {
    if screens == 2 && !name.ends_with(" (wide)") {
        format!("{name} (wide)")
    } else {
        name.to_owned()
    }
}

fn converted_frames(clip: &Clip, look: &Look, screens: usize) -> Vec<(Bitmap, u32)> {
    let (count, total) = (clip.pictures.len(), clip.millis());
    let starts: Vec<(usize, u32)> = if count <= MAX_FRAMES {
        let mut elapsed = 0;
        let start = |picture: &Picture| {
            let start = elapsed;
            elapsed += picture.millis;
            start
        };
        clip.pictures.iter().map(start).enumerate().collect()
    } else {
        (0..MAX_FRAMES as u32)
            .map(|frame| frame * total / MAX_FRAMES as u32)
            .map(|start| (clip.index_at(start as f32), start))
            .collect()
    };
    let mut frames: Vec<(Bitmap, u32)> = Vec::new();
    for (index, start) in starts {
        let bitmap = draw(
            &clip.pictures[index],
            look,
            SCREEN_WIDTH * screens,
            SCREEN_HEIGHT,
        );
        if frames.last().is_none_or(|(last, _)| *last != bitmap) {
            frames.push((bitmap, start.next_multiple_of(GIF_TICK)));
        }
    }
    let mut end = total.next_multiple_of(GIF_TICK);
    for (_, start) in frames.iter_mut().rev() {
        let delay = end - *start;
        end = std::mem::replace(start, delay);
    }
    frames
}

fn encode(frames: &[(Bitmap, u32)]) -> Result<Vec<u8>, MediaError> {
    let failed = |error: image::ImageError| MediaError::Unreadable(error.to_string());
    let mut bytes = Vec::new();
    let mut encoder = GifEncoder::new(&mut bytes);
    encoder.set_repeat(Repeat::Infinite).map_err(failed)?;
    for (bitmap, millis) in frames {
        let picture = RgbaImage::from_fn(bitmap.width as u32, bitmap.height as u32, |x, y| {
            let tone = if bitmap.is_lit(x as usize, y as usize) {
                255
            } else {
                0
            };
            Rgba([tone, tone, tone, 255])
        });
        let delay = Delay::from_numer_denom_ms(*millis, 1);
        encoder
            .encode_frame(Frame::from_parts(picture, 0, 0, delay))
            .map_err(failed)?;
    }
    drop(encoder);
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::{
        library::{BuiltIn, FolderLibrary},
        media::FileDecoder,
        screen_store::FileScreenStore,
    };
    use image::{Rgba, RgbaImage};

    fn studio(directory: &Path, built_in: &'static [BuiltIn]) -> Studio {
        Studio::new(
            Box::new(FileDecoder),
            Box::new(FileScreenStore::new(directory.join("screens"))),
            Box::new(FolderLibrary::new(directory.join("library"), built_in)),
            Box::new(FakeWeb),
        )
    }

    struct FakeWeb;

    impl GifSearch for FakeWeb {
        fn search(&self, theme: &str, _: usize) -> Result<Vec<String>, WebError> {
            Ok(vec![theme.to_owned(), "blank".to_owned()])
        }

        fn fetch(&self, ids: &[String], folder: &Path) -> Vec<PathBuf> {
            ids.iter()
                .map(|id| {
                    let path = folder.join(format!("{id}.gif"));
                    let mut encoder = GifEncoder::new(std::fs::File::create(&path).unwrap());
                    for left in [16, 22, 28] {
                        let picture = RgbaImage::from_fn(64, 64, |x, y| {
                            let inside = x.abs_diff(left + 12) + y.abs_diff(32) < 26;
                            let tone = if inside && id != "blank" { 255 } else { 0 };
                            Rgba([tone, tone, tone, 255])
                        });
                        let delay = Delay::from_numer_denom_ms(100, 1);
                        encoder
                            .encode_frame(Frame::from_parts(picture, 0, 0, delay))
                            .unwrap();
                    }
                    path
                })
                .collect()
        }
    }

    #[test]
    fn web_results_are_filtered_converted_and_kept() {
        let directory = tempfile::tempdir().unwrap();
        let studio = studio(directory.path(), &[]);
        let ids = studio.search_web("box", 0).unwrap();
        assert_eq!(ids.len(), 2);
        let found = studio.readable_from_web(&ids, 1).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].frames.len(), 3);
        assert_eq!(found[0].at(0), found[0].at(300));
        assert_ne!(found[0].at(0), found[0].at(150));
        let saved = studio.keep_from_web(&found[0], "box/../x", 1).unwrap();
        assert_eq!(
            saved.parent().unwrap(),
            directory.path().join("library/Converted")
        );
        let clip = FileDecoder.decode(&saved).unwrap();
        assert_eq!((clip.pictures[0].width, clip.millis()), (32, 300));
    }

    fn white(path: &Path, width: u32, height: u32) {
        RgbaImage::from_pixel(width, height, Rgba([255, 255, 255, 255]))
            .save(path)
            .unwrap();
    }

    #[test]
    fn imported_media_is_still_there_after_the_original_is_gone() {
        let directory = tempfile::tempdir().unwrap();
        let original = directory.path().join("logo.png");
        white(&original, 8, 8);
        let studio = || studio(directory.path(), &[]);
        studio().open().unwrap();
        let (media, clip) = studio().import(Side::Left, &original).unwrap();
        assert_eq!(media.name, "logo.png");
        let mut project = Project {
            started: true,
            ..Project::default()
        };
        project.panels[0].media = Some(media);
        studio().save(&project).unwrap();
        std::fs::remove_file(&original).unwrap();

        let (reopened, clips) = studio().open().unwrap();
        assert_eq!(reopened, project);
        assert_eq!(clips[0].as_deref(), Some(&*clip));
        assert!(clips[1].is_none());
    }

    #[test]
    fn a_file_that_cannot_be_read_is_not_kept() {
        let directory = tempfile::tempdir().unwrap();
        let original = directory.path().join("notes.txt");
        std::fs::write(&original, "text").unwrap();
        let screens = directory.path().join("screens");
        let studio = studio(directory.path(), &[]);
        assert!(studio.import(Side::Left, &original).is_err());
        assert!(!screens.exists());
    }

    const PIXEL: &[u8] = b"GIF89a\x01\x00\x01\x00\x80\x00\x00\xff\xff\xff\x00\x00\x00,\x00\x00\x00\x00\x01\x00\x01\x00\x00\x02\x02D\x01\x00;";

    #[test]
    fn a_new_project_starts_with_built_in_animations_only_once() {
        let directory = tempfile::tempdir().unwrap();
        let studio = || studio(directory.path(), &[("Cat.gif", PIXEL), ("Dog.gif", PIXEL)]);
        let (mut project, clips) = studio().open().unwrap();
        let names = project
            .panels
            .clone()
            .map(|panel| panel.media.unwrap().name);
        assert_eq!(names, ["Cat.gif", "Dog.gif"]);
        assert!(clips.iter().all(Option::is_some));

        project.panels = Default::default();
        studio().save(&project).unwrap();
        let (reopened, clips) = studio().open().unwrap();
        assert!(reopened.panels.iter().all(|panel| panel.media.is_none()));
        assert!(clips.iter().all(Option::is_none));
    }

    #[test]
    fn the_library_skips_broken_files_and_knows_wide_pictures() {
        let directory = tempfile::tempdir().unwrap();
        let studio = studio(directory.path(), &[]);
        assert!(studio.browse(1).unwrap().is_empty());
        white(&studio.library_folder().join("tall.png"), 32, 128);
        white(&studio.library_folder().join("wide.png"), 64, 128);
        std::fs::write(studio.library_folder().join("broken.gif"), "no").unwrap();
        for (screens, sizes) in [(1, [32 * 128, 32 * 128]), (2, [64 * 128, 64 * 128])] {
            let found = studio.browse(screens).unwrap();
            assert!(found.iter().all(|item| item.still.width == 32 * screens));
            let found: Vec<_> = found
                .iter()
                .map(|item| (&*item.name, item.spans_both_screens, item.still.lit_count()))
                .collect();
            assert_eq!(found, [("tall", false, sizes[0]), ("wide", true, sizes[1])]);
        }
    }

    #[test]
    fn long_animations_are_converted_without_changing_their_duration() {
        struct Long;
        impl MediaDecoder for Long {
            fn decode(&self, _: &Path) -> Result<Clip, MediaError> {
                let pictures = (0..400).map(|index| Picture {
                    width: 32,
                    height: 128,
                    luma: (0..32 * 128)
                        .map(|pixel| if (pixel + index) % 7 == 0 { 255 } else { 0 })
                        .collect(),
                    millis: 50,
                });
                Ok(Clip {
                    pictures: pictures.collect(),
                })
            }
        }
        let directory = tempfile::tempdir().unwrap();
        let studio = Studio::new(
            Box::new(Long),
            Box::new(FileScreenStore::new(directory.path().join("screens"))),
            Box::new(FolderLibrary::new(directory.path().join("library"), &[])),
            Box::new(FakeWeb),
        );
        let saved = studio.convert_to_library(Path::new("long.mov"), 1).unwrap();
        let clip = FileDecoder.decode(&saved).unwrap();
        assert!(clip.pictures.len() <= MAX_FRAMES);
        assert_eq!(clip.millis(), 20_000);
    }

    #[test]
    fn repeated_frames_are_stored_once() {
        let directory = tempfile::tempdir().unwrap();
        let source = directory.path().join("still.gif");
        let mut encoder = GifEncoder::new(std::fs::File::create(&source).unwrap());
        for tone in [255u8, 255, 255, 0] {
            let image = RgbaImage::from_pixel(32, 128, Rgba([tone, tone, tone, 255]));
            let delay = Delay::from_numer_denom_ms(100, 1);
            encoder
                .encode_frame(Frame::from_parts(image, 0, 0, delay))
                .unwrap();
        }
        drop(encoder);
        let studio = studio(directory.path(), &[]);
        let saved = studio.convert_to_library(&source, 1).unwrap();
        let delays: Vec<_> = studio
            .preview(&saved)
            .unwrap()
            .pictures
            .iter()
            .map(|picture| picture.millis)
            .collect();
        assert_eq!(delays, [300, 100]);
    }

    #[test]
    fn converts_and_stores_gifs_in_the_converted_shelf() {
        let directory = tempfile::tempdir().unwrap();
        let studio = studio(directory.path(), &[]);
        let source = directory.path().join("hero.gif");
        {
            let mut encoder = GifEncoder::new(std::fs::File::create(&source).unwrap());
            for tone in [255u8, 0u8] {
                let frame = RgbaImage::from_pixel(120, 120, Rgba([tone, tone, tone, 255]));
                encoder
                    .encode_frame(Frame::from_parts(
                        frame,
                        0,
                        0,
                        Delay::from_numer_denom_ms(80, 1),
                    ))
                    .unwrap();
            }
        }
        let saved = studio.convert_to_library(&source, 1).unwrap();
        assert!(saved.exists());
        assert_eq!(
            saved.parent().and_then(|p| p.file_name()).unwrap(),
            "Converted"
        );
        let decoded = studio.preview(&saved).unwrap();
        assert_eq!(decoded.pictures.len(), 2);
        assert_eq!(
            (decoded.pictures[0].width, decoded.pictures[0].height),
            (SCREEN_WIDTH, SCREEN_HEIGHT)
        );
        let listed = studio.browse(1).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].shelf, LibraryShelf::Converted);
        assert_eq!(listed[0].name, "hero");
    }
}
