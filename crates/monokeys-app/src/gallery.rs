use crate::i18n::t;
use crate::{
    app::MonoKeys,
    icons::Icon,
    navigation::Navigable,
    screens::{RemoveFromLibrary, RenameInLibrary, Screens},
    theme::Theme,
    widgets::{ButtonKind, button, heading, icon_button, section, segmented, tab, text_field},
};
use gpui::{
    AnyElement, Context, Div, ElementId, ExternalPaths, FocusHandle, FontWeight, KeyDownEvent,
    PathPromptOptions, RenderImage, SharedString, Stateful, Task, Window, canvas, div, fill, hsla,
    img, point, prelude::*, px, size,
};
use image::{Frame, Rgba, RgbaImage};
use monokeys_core::{
    domain::{
        port::{LibraryShelf, MediaError},
        screen::{Bitmap, Clip, SCREEN_HEIGHT, SCREEN_WIDTH},
    },
    usecase::studio::LibraryItem,
};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

const PIXEL: f32 = 2.;
const TEXTURE_SCALE: u32 = 4;
const LIT: Rgba<u8> = Rgba([244, 236, 216, 255]);
const DARK: Rgba<u8> = Rgba([9, 7, 7, 255]);
const PREVIEW_STEP: u32 = 50;
const SURROUNDINGS: f32 = 256.;
const NARROWEST_TILE: f32 = 122.;

pub struct Tile {
    pub item: LibraryItem,
    still: Arc<RenderImage>,
    focus: FocusHandle,
}

struct Preview {
    index: usize,
    clip: Option<Clip>,
    elapsed: u32,
    _player: Task<()>,
}

#[derive(Default)]
pub struct Gallery {
    pub tiles: Vec<Tile>,
    loading: bool,
    pub problem: Option<SharedString>,
    preview: Option<Preview>,
}

fn texture(bitmap: &Bitmap) -> Arc<RenderImage> {
    let (width, height) = (bitmap.width as u32, bitmap.height as u32);
    let pixels = RgbaImage::from_fn(width * TEXTURE_SCALE, height * TEXTURE_SCALE, |x, y| {
        let lit = bitmap.is_lit((x / TEXTURE_SCALE) as usize, (y / TEXTURE_SCALE) as usize);
        if lit { LIT } else { DARK }
    });
    Arc::new(RenderImage::new(vec![Frame::new(pixels)]))
}

pub fn moving_picture(bitmap: Bitmap) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            for (x, y, length) in bitmap.runs() {
                let origin = bounds.origin + point(px(x as f32 * PIXEL), px(y as f32 * PIXEL));
                let area = size(px(length as f32 * PIXEL), px(PIXEL));
                let lit = hsla(0.54, 0.55, 0.90, 1.);
                window.paint_quad(fill(gpui::Bounds::new(origin, area), lit));
            }
        },
    )
    .size_full()
}

pub fn picture_card(
    theme: &Theme,
    id: impl Into<ElementId>,
    width: usize,
    picture: AnyElement,
) -> Stateful<Div> {
    let hover = theme.control_hover;
    div()
        .id(id)
        .relative()
        .w_full()
        .when(width > SCREEN_WIDTH, |card| card.col_span(2))
        .p(px(10.))
        .flex()
        .flex_col()
        .items_center()
        .gap_2()
        .rounded(px(16.))
        .bg(theme.control)
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .active(|style| style.opacity(0.7))
        .reachable(theme)
        .child(
            div()
                .p(px(6.))
                .rounded(px(10.))
                .bg(hsla(0.6, 0.15, 0.03, 1.))
                .child(
                    div()
                        .w(px(width as f32 * PIXEL))
                        .h(px(SCREEN_HEIGHT as f32 * PIXEL))
                        .child(picture),
                ),
        )
}

impl Tile {
    pub fn grid(columns: u16) -> Div {
        div().flex_none().grid().grid_cols(columns).gap_3()
    }

    fn columns(window: &Window) -> u16 {
        let room = f32::from(window.viewport_size().width) - SURROUNDINGS;
        ((room / NARROWEST_TILE) as u16).max(2)
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

pub fn plain_name(name: &str) -> SharedString {
    name.trim_end_matches(" (wide)").to_owned().into()
}

impl Screens {
    fn release_pictures(&mut self, cx: &mut Context<Self>) {
        for tile in self
            .gallery
            .take()
            .into_iter()
            .flat_map(|gallery| gallery.tiles)
        {
            cx.drop_image(tile.still, None);
        }
    }

    pub fn browse(&mut self, cx: &mut Context<Self>) {
        self.release_pictures(cx);
        self.gallery = Some(Gallery {
            loading: true,
            ..Gallery::default()
        });
        let studio = self.studio.clone();
        let screens = self.project.screens_per_picture();
        cx.spawn(async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move {
                    let items = studio.browse(screens)?.into_iter();
                    let pictures = items.map(|item| (texture(&item.still), item));
                    Ok::<Vec<_>, MediaError>(pictures.collect())
                })
                .await;
            this.update(cx, |this, cx| {
                if let Some(gallery) = this.gallery.as_mut() {
                    gallery.loading = false;
                    match found {
                        Ok(pictures) => {
                            let tile = |(still, item)| Tile {
                                item,
                                still,
                                focus: cx.focus_handle(),
                            };
                            gallery.tiles = pictures.into_iter().map(tile).collect();
                        }
                        Err(error) => gallery.problem = Some(t(error.to_string())),
                    }
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    pub fn close_library(&mut self, cx: &mut Context<Self>) {
        self.release_pictures(cx);
        self.leave_web();
        self.library_search.clear();
        cx.notify();
    }

    pub fn pick(&mut self, index: usize, cx: &mut Context<Self>) {
        let picked = self
            .gallery
            .as_ref()
            .and_then(|gallery| gallery.tiles.get(index))
            .map(|tile| tile.item.path.clone());
        if let Some(path) = picked {
            self.import(self.source_side(), path, cx);
        }
    }

    fn item(&self, index: usize) -> Option<&LibraryItem> {
        Some(&self.gallery.as_ref()?.tiles.get(index)?.item)
    }

    pub fn toggle_hidden(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(item) = self.item(index) else {
            return;
        };
        let (path, hidden) = (item.path.clone(), !item.hidden);
        let result = self.studio.set_hidden(&path, hidden);
        if let Some(gallery) = self.gallery.as_mut() {
            match result {
                Ok(()) => gallery.tiles[index].item.hidden = hidden,
                Err(error) => gallery.problem = Some(t(error.to_string())),
            }
        }
        cx.notify();
    }

    pub fn ask_rename(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(item) = self.item(index) {
            cx.emit(RenameInLibrary {
                name: item.name.clone(),
                path: item.path.clone(),
            });
        }
    }

    pub fn rename_in_library(&mut self, path: PathBuf, new_name: String, cx: &mut Context<Self>) {
        let studio = self.studio.clone();
        cx.spawn(async move |this, cx| {
            let renaming = path.clone();
            let renamed = cx
                .background_executor()
                .spawn(async move { studio.rename_in_library(&renaming, &new_name) })
                .await;
            this.update(cx, |this, cx| {
                if let Some(gallery) = this.gallery.as_mut() {
                    match renamed {
                        Ok((new_path, clean_name)) => {
                            gallery.problem = None;
                            if let Some(tile) =
                                gallery.tiles.iter_mut().find(|tile| tile.item.path == path)
                            {
                                tile.item.path = new_path;
                                tile.item.name = clean_name;
                            }
                        }
                        Err(error) => gallery.problem = Some(t(error.to_string())),
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn step_out_of_library(&mut self, cx: &mut Context<Self>) -> bool {
        if self.gallery.is_none() {
            return false;
        }
        if self.on_web {
            self.show_web(false, cx);
        } else if self.library_search.is_empty() {
            self.close_library(cx);
        } else {
            self.library_search.clear();
            cx.notify();
        }
        true
    }

    pub fn choose_to_convert(&mut self, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some(t("Convert")),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = paths.await {
                this.update(cx, |this, cx| this.convert_to_library(paths, cx))
                    .ok();
            }
        })
        .detach();
    }

    pub fn convert_to_library(&mut self, sources: Vec<PathBuf>, cx: &mut Context<Self>) {
        let total = sources.len();
        if self.converting.is_some() || total == 0 {
            return;
        }
        self.converting = Some((1, total));
        if let Some(gallery) = self.gallery.as_mut() {
            gallery.problem = None;
        }
        cx.notify();
        let screens = self.project.screens_per_picture();
        let studio = self.studio.clone();
        cx.spawn(async move |this, cx| {
            let mut problem = None;
            let mut converted = 0;
            for (index, source) in sources.into_iter().enumerate() {
                let shown = this.update(cx, |this, cx| {
                    this.converting = Some((index + 1, total));
                    cx.notify();
                });
                if shown.is_err() {
                    return;
                }
                let studio = studio.clone();
                let outcome = cx
                    .background_executor()
                    .spawn(async move {
                        studio
                            .convert_to_library(&source, screens)
                            .map_err(|error| {
                                format!("{}: {}", file_name(&source), t(error.to_string()))
                            })
                    })
                    .await;
                match outcome {
                    Ok(_) => converted += 1,
                    Err(error) => problem = Some(SharedString::from(error)),
                }
            }
            this.update(cx, |this, cx| {
                this.converting = None;
                if this.gallery.is_some() {
                    if converted > 0 {
                        this.shelf = Some(LibraryShelf::Converted);
                        this.browse(cx);
                    }
                    if let Some(gallery) = this.gallery.as_mut() {
                        gallery.problem = problem;
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn ask_removal(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(item) = self.item(index) {
            cx.emit(RemoveFromLibrary {
                name: item.name.clone(),
                path: item.path.clone(),
            });
        }
    }

    pub fn remove_from_library(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let studio = self.studio.clone();
        cx.spawn(async move |this, cx| {
            let removing = path.clone();
            let removed = cx
                .background_executor()
                .spawn(async move { studio.remove_from_library(&removing) })
                .await;
            this.update(cx, |this, cx| {
                if let Some(gallery) = this.gallery.as_mut() {
                    gallery.preview = None;
                    match removed {
                        Ok(()) => {
                            if let Some(index) =
                                gallery.tiles.iter().position(|tile| tile.item.path == path)
                            {
                                let tile = gallery.tiles.remove(index);
                                cx.drop_image(tile.still, None);
                            }
                        }
                        Err(error) => gallery.problem = Some(t(error.to_string())),
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn hover(&mut self, index: usize, inside: bool, cx: &mut Context<Self>) {
        let studio = self.studio.clone();
        let Some(gallery) = self.gallery.as_mut() else {
            return;
        };
        let current = gallery.preview.as_ref().map(|preview| preview.index);
        if !inside {
            if current == Some(index) {
                gallery.preview = None;
                cx.notify();
            }
            return;
        }
        let Some(tile) = gallery.tiles.get(index) else {
            return;
        };
        if current == Some(index) {
            return;
        }
        let path = tile.item.path.clone();
        let player = cx.spawn(async move |this, cx| {
            let decoded = cx
                .background_executor()
                .spawn(async move { studio.preview(&path) })
                .await;
            let Ok(clip) = decoded else {
                return;
            };
            let mut clip = Some(clip);
            loop {
                let playing = this.update(cx, |this, cx| {
                    let preview = this
                        .gallery
                        .as_mut()
                        .and_then(|gallery| gallery.preview.as_mut())?;
                    if let Some(clip) = clip.take() {
                        preview.clip = Some(clip);
                    } else {
                        preview.elapsed = preview.elapsed.wrapping_add(PREVIEW_STEP);
                    }
                    cx.notify();
                    Some(())
                });
                if !matches!(playing, Ok(Some(()))) {
                    return;
                }
                let step = Duration::from_millis(u64::from(PREVIEW_STEP));
                cx.background_executor().timer(step).await;
            }
        });
        gallery.preview = Some(Preview {
            index,
            clip: None,
            elapsed: 0,
            _player: player,
        });
        cx.notify();
    }

    pub fn previewing(&self) -> Option<(usize, u32)> {
        let preview = self.gallery.as_ref()?.preview.as_ref()?;
        preview.clip.as_ref()?;
        Some((preview.index, preview.elapsed))
    }

    fn tile(
        &self,
        gallery: &Gallery,
        index: usize,
        theme: Theme,
        window: &Window,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let tile = &gallery.tiles[index];
        let preview = gallery
            .preview
            .as_ref()
            .filter(|preview| preview.index == index);
        let screens = self.project.screens_per_picture();
        let moving = preview
            .and_then(|preview| {
                preview
                    .clip
                    .as_ref()?
                    .preview(preview.elapsed, &tile.item.look, screens)
            })
            .map(|bitmap| moving_picture(bitmap).into_any_element());
        let picture = moving.unwrap_or_else(|| img(tile.still.clone()).size_full().into_any());
        let tools_shown =
            window.last_input_was_keyboard() && tile.focus.contains_focused(window, cx);
        picture_card(&theme, ("animation", index), tile.item.still.width, picture)
            .track_focus(&tile.focus)
            .group(SharedString::from(format!("tile-{index}")))
            .on_hover(cx.listener(move |this, inside: &bool, _, cx| this.hover(index, *inside, cx)))
            .on_click(cx.listener(move |this, _, _, cx| this.pick(index, cx)))
            .child(
                div()
                    .w_full()
                    .text_center()
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .truncate()
                    .child(plain_name(&tile.item.name)),
            )
            .child(
                div()
                    .absolute()
                    .bottom(px(5.))
                    .flex()
                    .items_center()
                    .px_1()
                    .rounded_full()
                    .bg(theme.elevated)
                    .border_1()
                    .border_color(theme.border)
                    .when(!tools_shown, |tools| tools.invisible())
                    .group_hover(SharedString::from(format!("tile-{index}")), |style| {
                        style.visible()
                    })
                    .child(icon_button(
                        &theme,
                        ("rename-animation", index),
                        Icon::Text,
                        theme.muted,
                        cx.listener(move |this, _, _, cx| this.ask_rename(index, cx)),
                    ))
                    .child(icon_button(
                        &theme,
                        ("hide-animation", index),
                        if tile.item.hidden {
                            Icon::Show
                        } else {
                            Icon::Hide
                        },
                        theme.muted,
                        cx.listener(move |this, _, _, cx| this.toggle_hidden(index, cx)),
                    ))
                    .child(icon_button(
                        &theme,
                        ("remove-animation", index),
                        Icon::Trash,
                        theme.danger,
                        cx.listener(move |this, _, _, cx| this.ask_removal(index, cx)),
                    )),
            )
            .when(tile.item.hidden, |tile| tile.opacity(0.5))
    }

    fn is_listed(&self, item: &LibraryItem) -> bool {
        let query = self.library_search.trim().to_lowercase();
        (self.showing_hidden || !item.hidden)
            && self.shelf.is_none_or(|shelf| item.shelf == shelf)
            && item.name.to_lowercase().contains(&query)
    }

    pub fn library_page(
        &self,
        gallery: &Gallery,
        window: &Window,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let theme = self.theme;
        let columns = Tile::columns(window);
        let shelf = |title: &'static str, kind: LibraryShelf, empty: &'static str| {
            let tiles: Vec<_> = (0..gallery.tiles.len())
                .filter(|&index| {
                    let item = &gallery.tiles[index].item;
                    item.shelf == kind && self.is_listed(item)
                })
                .map(|index| self.tile(gallery, index, theme, window, cx))
                .collect();
            if tiles.is_empty() && (self.shelf.is_some() || !self.library_search.is_empty()) {
                return None;
            }
            if tiles.is_empty() && kind != LibraryShelf::BuiltIn && self.shelf.is_none() {
                return None;
            }
            let count = tiles.len();
            let note = tiles.is_empty().then(|| {
                div().text_color(theme.muted).child(t(if gallery.loading {
                    "Loading…"
                } else {
                    empty
                }))
            });
            Some(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .gap_3()
                    .child(div().flex().gap_2().child(section(&theme, title)).when(
                        count > 0,
                        |header| {
                            header.child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(theme.muted.opacity(0.7))
                                    .child(count.to_string()),
                            )
                        },
                    ))
                    .children(note)
                    .child(Tile::grid(columns).children(tiles)),
            )
        };
        let nothing = !gallery.loading
            && !gallery.tiles.is_empty()
            && !gallery.tiles.iter().any(|tile| self.is_listed(&tile.item));
        let choices = [
            ("All", None),
            ("Converted", Some(LibraryShelf::Converted)),
            ("In your folder", Some(LibraryShelf::Own)),
            ("Built in", Some(LibraryShelf::BuiltIn)),
        ]
        .map(|(title, choice)| {
            tab(
                &theme,
                title,
                title,
                !self.on_web && self.shelf == choice,
                cx.listener(move |this, _, _, cx| {
                    this.shelf = choice;
                    this.show_web(false, cx);
                }),
            )
        });
        let web_tab = tab(
            &theme,
            "from-the-web",
            "From the web",
            self.on_web,
            cx.listener(|this, _, _, cx| this.show_web(true, cx)),
        );
        let folder = self.studio.library_folder().to_path_buf();
        let hidden = gallery.tiles.iter().filter(|tile| tile.item.hidden).count();
        let problem = gallery
            .problem
            .clone()
            .or_else(|| self.problem.clone().map(t));
        let header = div()
            .flex_none()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().child(heading(
                        &theme,
                        "Library",
                        format!("Click an animation to use it on: {}", self.target_title()),
                    )))
                    .when(hidden > 0, |header| {
                        header.child(button(
                            &theme,
                            "show-hidden",
                            Some(if self.showing_hidden {
                                Icon::Hide
                            } else {
                                Icon::Show
                            }),
                            if self.showing_hidden {
                                "Stop showing hidden".to_owned()
                            } else {
                                format!("Show hidden ({hidden})")
                            },
                            ButtonKind::Plain,
                            cx.listener(|this, _, _, cx| {
                                this.showing_hidden = !this.showing_hidden;
                                cx.notify();
                            }),
                        ))
                    })
                    .child(button(
                        &theme,
                        "convert-gif",
                        Some(Icon::Import),
                        match self.converting {
                            Some((current, total)) => format!("Converting {current} of {total}…"),
                            None => "Convert files…".to_owned(),
                        },
                        ButtonKind::Plain,
                        cx.listener(|this, _, _, cx| this.choose_to_convert(cx)),
                    ))
                    .child(button(
                        &theme,
                        "open-folder",
                        Some(Icon::Folder),
                        "Open Folder",
                        ButtonKind::Plain,
                        move |_, _, cx| cx.open_with_system(&folder),
                    ))
                    .child(icon_button(
                        &theme,
                        "refresh-library",
                        Icon::Turn,
                        theme.text,
                        cx.listener(|this, _, _, cx| this.browse(cx)),
                    ))
                    .child(button(
                        &theme,
                        "close-library",
                        None,
                        "Done",
                        ButtonKind::Primary,
                        cx.listener(|this, _, _, cx| this.close_library(cx)),
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(segmented(&theme, choices.into_iter().chain([web_tab])))
                    .child(if self.on_web {
                        self.web_search_field(window, cx)
                    } else {
                        div().child(
                            text_field(
                                &theme,
                                "library-search",
                                &self.library_focus,
                                &self.library_search,
                                t("Search animations"),
                                window,
                                cx.listener(|this, event: &KeyDownEvent, _, cx| {
                                    let focus = this.library_focus.clone();
                                    if MonoKeys::edit_text(
                                        &mut this.library_search,
                                        &focus,
                                        event,
                                        cx,
                                        false,
                                    ) {
                                        cx.stop_propagation();
                                        cx.notify();
                                    }
                                }),
                            )
                            .w(px(220.)),
                        )
                    }),
            )
            .children(problem.map(|problem| div().text_color(theme.danger).child(problem)));
        div()
            .id("library-page")
            .on_drop(cx.listener(|this, dropped: &ExternalPaths, _, cx| {
                this.convert_to_library(dropped.paths().to_vec(), cx)
            }))
            .size_full()
            .p_6()
            .flex()
            .flex_col()
            .gap_5()
            .child(header)
            .child(
                div()
                    .id("library-shelves")
                    .flex_1()
                    .min_h_0()
                    .scrolls_to_focus("library-shelves")
                    .flex()
                    .flex_col()
                    .gap_5()
                    .map(|page| {
                        if self.on_web {
                            page.child(self.web_results(columns, cx))
                        } else {
                            page
                    .when(nothing, |shelves| {
                        shelves.child(
                            div()
                                .text_color(theme.muted)
                                .child(t("No animation with this name.")),
                        )
                    })
                    .children(shelf(
                        "Converted",
                        LibraryShelf::Converted,
                        "Nothing converted yet. Drop GIFs, pictures or videos here, or use Convert files…",
                    ))
                    .children(shelf(
                        "In your folder",
                        LibraryShelf::Own,
                        "Nothing here yet. Put GIF, PNG, JPEG or WebP files in the folder",
                    ))
                    .children(shelf(
                        "Built in",
                        LibraryShelf::BuiltIn,
                        "No built-in animations",
                    ))
                        }
                    }),
            )
            .when(self.on_web, |page| page.child(self.web_notice()))
    }
}
