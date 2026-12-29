use gpui::{AssetSource, Hsla, SharedString, Svg, prelude::*, px, svg};
use std::borrow::Cow;

macro_rules! icons {
    ($($name:ident => $file:literal),* $(,)?) => {
        #[derive(Clone, Copy, PartialEq, Eq)]
        pub enum Icon { $($name),* }

        impl Icon {
            fn path(self) -> &'static str {
                match self { $(Icon::$name => concat!("icons/", $file, ".svg")),* }
            }
        }

        const FILES: &[(&str, &[u8])] = &[
            $((
                concat!("icons/", $file, ".svg"),
                include_bytes!(concat!("../assets/icons/", $file, ".svg")),
            )),*
        ];
    };
}

icons! {
    Keyboard => "keyboard",
    Macros => "macros",
    Combos => "combos",
    Tap => "tap",
    Lighting => "lighting",
    Settings => "settings",
    Search => "search",
    Import => "import",
    Export => "export",
    Plus => "plus",
    Minus => "minus",
    Trash => "trash",
    Arrow => "arrow",
    Text => "text",
    Down => "down",
    Up => "up",
    Clock => "clock",
    Screens => "screens",
    Play => "play",
    Pause => "pause",
    Turn => "turn",
    Picture => "picture",
    Library => "library",
    Folder => "folder",
    Show => "show",
    Hide => "hide",
    Back => "back",
    Close => "close",
    Help => "help",
    Heart => "heart",
    Pencil => "pencil",
    Copy => "copy",
}

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        Ok(FILES
            .iter()
            .find(|(name, _)| *name == path)
            .map(|(_, bytes)| Cow::Borrowed(*bytes)))
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(FILES
            .iter()
            .filter(|(name, _)| name.starts_with(path))
            .map(|(name, _)| SharedString::from(*name))
            .collect())
    }
}

pub fn icon(icon: Icon, size: f32, color: Hsla) -> Svg {
    svg()
        .path(icon.path())
        .flex_none()
        .size(px(size))
        .text_color(color)
}
