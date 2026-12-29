use crate::i18n::t;
use crate::{
    app::MonoKeys,
    gallery::{Gallery, plain_name},
    icons::{Icon, icon},
    navigation::Navigable,
    text_input::ascii,
    theme::Theme,
    web::Web,
    widgets::{
        ButtonKind, button, card, chip, group, heading, icon_button, labelled, section, segmented,
        setting, slider, stepper, tab, text_field, toggle,
    },
};
use gpui::{
    AnyElement, ClickEvent, Context, Div, EventEmitter, ExternalPaths, FocusHandle, FontWeight,
    KeyDownEvent, SharedString, Task, Window, canvas, div, fill, hsla, point, prelude::*, px, size,
};
use monokeys_core::{
    domain::caption::{HOST_SLOTS, Item, LAYER_NAMES, Motion, Place, Sample, ScreenSettings, Text},
    domain::port::LibraryShelf,
    domain::screen::{
        Area, Arrangement, Bitmap, FRAME_BYTES, FRAME_RATES, Look, MIN_AREA, NEVER_SLEEP, PARTS,
        Project, Room, SCREEN_HEIGHT, SCREEN_WIDTH, Scaling, Shading, Side, compose,
    },
    usecase::studio::{Clips, Studio},
};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

const PIXEL: f32 = 3.;
const LOOK_STEP: f32 = 0.01;
const PAUSED_POLL: Duration = Duration::from_millis(200);

pub type Frames = Arc<[Vec<Bitmap>; 2]>;

#[derive(Clone)]
pub struct Delivery {
    pub frames: Frames,
    pub rate: u8,
    pub settings: [ScreenSettings; 2],
    pub needs_the_mac: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Animation,
    Text,
}

#[derive(Clone, Copy)]
enum Field {
    Message,
    LayerName(usize),
}

pub struct SendToKeyboard;

impl EventEmitter<SendToKeyboard> for Screens {}

pub struct NameLayer {
    pub layer: u8,
    pub name: String,
}

impl EventEmitter<NameLayer> for Screens {}

pub struct NumberLayers {
    pub clears: bool,
}

impl EventEmitter<NumberLayers> for Screens {}

pub struct RemoveFromLibrary {
    pub name: String,
    pub path: PathBuf,
}

impl EventEmitter<RemoveFromLibrary> for Screens {}

pub struct RenameInLibrary {
    pub name: String,
    pub path: PathBuf,
}

impl EventEmitter<RenameInLibrary> for Screens {}

const QUICK_TEXTS: [(&str, &[Item]); 6] = [
    ("No text", &[]),
    ("Layer only", &[Item::Layer]),
    ("Status", &[Item::Layer, Item::Battery, Item::Clock]),
    (
        "Typing",
        &[Item::Layer, Item::CapsLock, Item::Modifiers, Item::Speed],
    ),
    ("Media", &[Item::NowPlaying, Item::Volume, Item::Mic]),
    ("Focus", &[Item::Layer, Item::Pomodoro, Item::Cpu]),
];

fn explanation(item: Item) -> &'static str {
    match item {
        Item::Layer => "Name of the layer in use",
        Item::CapsLock => "Appears only while Caps Lock is on",
        Item::Modifiers => "Active Cmd, Opt, Ctrl and Shift keys",
        Item::Speed => "Words per minute",
        Item::Battery => "Charge of this Mac",
        Item::Clock => "Time of this Mac",
        Item::NowPlaying => "Current Spotify or Apple Music track",
        Item::Mic => "Shows when a meeting or call app is open",
        Item::Pomodoro => "Countdown timer from MonoKeys",
        Item::Volume => "Output volume of this Mac",
        Item::Cpu => "Current CPU load of this Mac",
        Item::Status => "Custom Mac status badge",
        Item::Message => "Any short text you want",
    }
}

pub fn default_host_texts() -> [Text; HOST_SLOTS] {
    [
        *b"B --%", *b"--:--", *b"-----", *b"     ", *b"25:00", *b"V --%", *b"C --%", *b"MAC  ",
    ]
}

pub struct Screens {
    pub theme: Theme,
    pub project: Project,
    pub frames: Frames,
    pub side: Side,
    pub tool: Tool,
    pub fine_tuning: bool,
    pub layers: usize,
    pub showing_hidden: bool,
    pub shelf: Option<LibraryShelf>,
    pub library_search: String,
    pub on_web: bool,
    pub web: Web,
    pub library_focus: FocusHandle,
    pub host: Option<[Text; HOST_SLOTS]>,
    pub pomodoro_ends: Option<std::time::Instant>,
    pub pomodoro_is_break: bool,
    pub sim_typing: bool,
    pub sim_wpm: u8,
    pub sim_reactive: usize,
    pub layer_titles: Option<Vec<String>>,
    message_focus: FocusHandle,
    name_focus: [FocusHandle; LAYER_NAMES],
    pub playing: bool,
    pub position: usize,
    pub loading: bool,
    pub problem: Option<SharedString>,
    pub gallery: Option<Gallery>,
    pub converting: Option<(usize, usize)>,
    pub studio: Arc<Studio>,
    clips: Clips,
    framings: [Look; 2],
    rendering: bool,
    outdated: bool,
    _opening: Task<()>,
    player: Option<Task<()>>,
}

pub fn duration(seconds: u16) -> String {
    if seconds < 60 {
        format!("{seconds} s")
    } else {
        format!("{} min", seconds / 60)
    }
}

fn signed(value: f32) -> String {
    format!("{:+}", (value * 100.).round() + 0.)
}

impl Screens {
    pub fn new(studio: Arc<Studio>, theme: Theme, cx: &mut Context<Self>) -> Self {
        let opening = {
            let studio = studio.clone();
            cx.spawn(async move |this, cx| {
                let opened = cx
                    .background_executor()
                    .spawn(async move { studio.open() })
                    .await;
                this.update(cx, |this, cx| {
                    this.loading = false;
                    match opened {
                        Ok((project, clips)) => {
                            this.project = project;
                            this.clips = clips;
                            this.measure();
                            this.redraw(cx);
                        }
                        Err(error) => this.problem = Some(error.to_string().into()),
                    }
                    cx.notify();
                })
                .ok();
            })
        };
        Self {
            theme,
            project: Project::default(),
            frames: Arc::default(),
            side: Side::Left,
            tool: Tool::Animation,
            fine_tuning: false,
            layers: 4,
            showing_hidden: false,
            shelf: None,
            library_search: String::new(),
            on_web: false,
            web: Web::new(cx.focus_handle()),
            library_focus: cx.focus_handle(),
            host: None,
            pomodoro_ends: None,
            pomodoro_is_break: false,
            sim_typing: true,
            sim_wpm: 72,
            sim_reactive: 0,
            message_focus: cx.focus_handle(),
            layer_titles: None,
            name_focus: std::array::from_fn(|_| cx.focus_handle()),
            playing: true,
            position: 0,
            loading: true,
            problem: None,
            gallery: None,
            converting: None,
            studio,
            clips: Clips::default(),
            framings: Default::default(),
            rendering: false,
            outdated: false,
            _opening: opening,
            player: None,
        }
    }

    pub fn set_visible(&mut self, visible: bool, cx: &mut Context<Self>) {
        self.player = visible.then(|| Self::play(cx));
    }

    fn play(cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            loop {
                let Ok(wait) = this.update(cx, |this, cx| {
                    let moving = this.playing
                        && this.gallery.is_none()
                        && this.length() > 1
                        && cx.active_window().is_some();
                    if !moving {
                        return PAUSED_POLL;
                    }
                    this.position = (this.position + 1) % this.length();
                    cx.notify();
                    let active_motion = this.project.panels[this.side.index()].motion;
                    let base = 1. / f32::from(this.project.frame_rate);
                    let secs = match active_motion {
                        Motion::WpmSpeed => {
                            let scale = 0.25 + (f32::from(this.sim_wpm.min(120)) / 120.) * 2.25;
                            (base / scale).clamp(0.016, 0.4)
                        }
                        _ => base,
                    };
                    Duration::from_secs_f32(secs)
                }) else {
                    return;
                };
                cx.background_executor().timer(wait).await;
            }
        })
    }

    pub fn is_settled(&self) -> bool {
        !self.loading && !self.rendering
    }

    pub fn length(&self) -> usize {
        self.frames.iter().map(Vec::len).max().unwrap_or(0)
    }

    pub fn delivery(&self) -> Delivery {
        Delivery {
            frames: self.frames.clone(),
            rate: self.project.frame_rate,
            settings: Side::ALL.map(|side| self.project.settings(side)),
            needs_the_mac: self.project.needs_the_mac(),
        }
    }

    pub fn target_title(&self) -> SharedString {
        match (self.project.arrangement, self.side) {
            (Arrangement::Separate, Side::Left) => t("Left screen"),
            (Arrangement::Separate, Side::Right) => t("Right screen"),
            _ => t("Both screens"),
        }
    }

    pub fn source_side(&self) -> Side {
        match self.project.arrangement {
            Arrangement::Separate => self.side,
            Arrangement::Mirror | Arrangement::Span => Side::Left,
        }
    }

    fn look(&self) -> &Look {
        &self.project.panels[self.source_side().index()].look
    }

    pub fn edit(&mut self, change: impl FnOnce(&mut Project), cx: &mut Context<Self>) {
        if self.loading {
            return;
        }
        change(&mut self.project);
        self.redraw(cx);
        cx.notify();
    }

    fn measure(&mut self) {
        let screens = self.project.screens_per_picture();
        self.framings = self.clips.each_ref().map(|clip| {
            clip.as_ref()
                .map_or_else(Look::default, |clip| clip.framing(screens))
        });
    }

    fn fresh_look(&self) -> Look {
        self.framings[self.source_side().index()]
    }

    pub fn arrange(&mut self, arrangement: Arrangement, cx: &mut Context<Self>) {
        if self.loading {
            return;
        }
        let before = self.framings;
        self.project.arrangement = arrangement;
        self.measure();
        let framings = self.framings;
        self.edit(
            |project| {
                for (index, panel) in project.panels.iter_mut().enumerate() {
                    if panel.look == before[index] {
                        panel.look = framings[index];
                    }
                }
            },
            cx,
        );
    }

    pub fn restyle(&mut self, change: impl FnOnce(&mut Look), cx: &mut Context<Self>) {
        let index = self.source_side().index();
        self.edit(|project| change(&mut project.panels[index].look), cx);
    }

    fn redraw(&mut self, cx: &mut Context<Self>) {
        if self.rendering {
            self.outdated = true;
            return;
        }
        self.rendering = true;
        self.outdated = false;
        let (project, clips, studio) = (
            self.project.clone(),
            self.clips.clone(),
            self.studio.clone(),
        );
        cx.spawn(async move |this, cx| {
            let (frames, saved) = cx
                .background_executor()
                .spawn(async move {
                    let [left, right] = &clips;
                    let frames = compose(&project, [left.as_deref(), right.as_deref()]);
                    (frames, studio.save(&project))
                })
                .await;
            this.update(cx, |this, cx| {
                this.rendering = false;
                this.frames = Arc::new(frames);
                this.position = this.position.min(this.length().saturating_sub(1));
                if let Err(error) = saved {
                    this.problem = Some(error.to_string().into());
                }
                if this.outdated {
                    this.redraw(cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn import(&mut self, side: Side, path: PathBuf, cx: &mut Context<Self>) {
        if self.loading {
            return;
        }
        self.loading = true;
        self.problem = None;
        cx.notify();
        let studio = self.studio.clone();
        cx.spawn(async move |this, cx| {
            let imported = cx
                .background_executor()
                .spawn(async move { studio.import(side, &path) })
                .await;
            this.update(cx, |this, cx| {
                this.loading = false;
                match imported {
                    Ok((media, clip)) => {
                        let replaced = this.project.panels[side.index()].media.replace(media);
                        this.close_library(cx);
                        this.clips[side.index()] = Some(clip);
                        this.measure();
                        this.project.panels[side.index()].look = this.framings[side.index()];
                        this.position = 0;
                        this.playing = true;
                        this.redraw(cx);
                        if let Some(media) = replaced {
                            this.studio.forget(&media).ok();
                        }
                    }
                    Err(error) => this.problem = Some(error.to_string().into()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn remove(&mut self, cx: &mut Context<Self>) {
        if self.loading {
            return;
        }
        let index = self.source_side().index();
        if let Some(media) = self.project.panels[index].media.take() {
            self.studio.forget(&media).ok();
        }
        self.clips[index] = None;
        self.redraw(cx);
        cx.notify();
    }

    fn arrangement_tabs(&self, cx: &Context<Self>) -> Div {
        let theme = self.theme;
        segmented(
            &theme,
            Arrangement::ALL.map(|arrangement| {
                tab(
                    &theme,
                    arrangement.title(),
                    arrangement.title(),
                    self.project.arrangement == arrangement,
                    cx.listener(move |this, _, _, cx| this.arrange(arrangement, cx)),
                )
                .flex_auto()
                .justify_center()
            }),
        )
    }

    pub fn pomodoro_text(&self) -> Option<String> {
        let end = self.pomodoro_ends?;
        let now = std::time::Instant::now();
        if now >= end {
            return Some(if self.pomodoro_is_break {
                "WORK!".into()
            } else {
                "DONE!".into()
            });
        }
        let secs = end.duration_since(now).as_secs();
        Some(format!("{:02}:{:02}", secs / 60, secs % 60))
    }

    pub fn start_pomodoro(&mut self, minutes: u64, is_break: bool, cx: &mut Context<Self>) {
        self.pomodoro_ends = Some(std::time::Instant::now() + Duration::from_secs(minutes * 60));
        self.pomodoro_is_break = is_break;
        cx.notify();
    }

    pub fn stop_pomodoro(&mut self, cx: &mut Context<Self>) {
        self.pomodoro_ends = None;
        self.pomodoro_is_break = false;
        cx.notify();
    }

    pub fn apply_project(&mut self, project: Project, cx: &mut Context<Self>) {
        self.project = project.sanitized();
        self.studio.save(&self.project).ok();
        self.redraw(cx);
        cx.notify();
    }

    fn displayed_frame(&self, side: Side) -> usize {
        let len = self.frames[side.index()].len();
        if len == 0 {
            return 0;
        }
        match self.project.panels[side.index()].motion {
            Motion::Typing if !self.sim_typing => 0,
            Motion::Reactive => self.sim_reactive % len,
            _ => self.position % len,
        }
    }

    pub fn mini_oled(&self, side: Side, pixel: f32) -> AnyElement {
        let frames = self.frames.clone();
        let frame_idx = self.displayed_frame(side);
        let panel = &self.project.panels[side.index()];
        let caption = panel.caption.clone();
        let invert = panel.invert;
        let brightness = (panel.brightness as f32 / 255.).clamp(0.2, 1.0);
        let mut host = self.host.unwrap_or_else(default_host_texts);
        if let Some(pomo) = self.pomodoro_text() {
            host[4] = monokeys_core::domain::caption::padded(&pomo);
        }
        let sample = Sample {
            layer: self.project.layer_text(0),
            host,
            wpm: self.sim_wpm,
        };
        let width = SCREEN_WIDTH as f32 * pixel;
        let height = SCREEN_HEIGHT as f32 * pixel;
        div()
            .w(px(width))
            .h(px(height))
            .rounded(px(4.))
            .bg(if invert {
                hsla(0.54, 0.55, 0.90 * brightness, 1.)
            } else {
                hsla(0., 0., 0.04, 1.)
            })
            .overflow_hidden()
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        let frames = &frames[side.index()];
                        let mut shown = match frames.len() {
                            0 => Bitmap::dark(SCREEN_WIDTH, SCREEN_HEIGHT),
                            length => frames[frame_idx % length].clone(),
                        };
                        caption.write_on(&mut shown, &sample);
                        let lit = if invert {
                            hsla(0., 0., 0.04, 1.)
                        } else {
                            hsla(0.54, 0.55, 0.90 * brightness, 1.)
                        };
                        for (x, y, length) in shown.runs() {
                            let origin =
                                bounds.origin + point(px(x as f32 * pixel), px(y as f32 * pixel));
                            let area = size(px(length as f32 * pixel), px(pixel));
                            window.paint_quad(fill(gpui::Bounds::new(origin, area), lit));
                        }
                    },
                )
                .size_full(),
            )
            .into_any_element()
    }

    fn screen(&self, side: Side, cx: &Context<Self>) -> AnyElement {
        let theme = self.theme;
        let separate = self.project.arrangement == Arrangement::Separate;
        let selected = self.side == side;
        let frames = self.frames.clone();
        let count = frames[side.index()].len();
        let frame_idx = self.displayed_frame(side);
        let panel = &self.project.panels[side.index()];
        let caption = panel.caption.clone();
        let invert = panel.invert;
        let brightness = (panel.brightness as f32 / 255.).clamp(0.2, 1.0);
        let written = !caption.is_empty();
        let mut host = self.host.unwrap_or_else(default_host_texts);
        if let Some(pomo) = self.pomodoro_text() {
            host[4] = monokeys_core::domain::caption::padded(&pomo);
        }
        let sample = Sample {
            layer: self.project.layer_text(0),
            host,
            wpm: self.sim_wpm,
        };
        let target = if separate { side } else { Side::Left };
        let glass = canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let frames = &frames[side.index()];
                let mut shown = match frames.len() {
                    0 => Bitmap::dark(SCREEN_WIDTH, SCREEN_HEIGHT),
                    length => frames[frame_idx % length].clone(),
                };
                caption.write_on(&mut shown, &sample);
                let lit = if invert {
                    hsla(0., 0., 0.04, 1.)
                } else {
                    hsla(0.54, 0.55, 0.90 * brightness, 1.)
                };
                if invert {
                    window.paint_quad(fill(bounds, hsla(0.54, 0.55, 0.90 * brightness, 1.)));
                }
                for (x, y, length) in shown.runs() {
                    let origin = bounds.origin + point(px(x as f32 * PIXEL), px(y as f32 * PIXEL));
                    let area = size(px(length as f32 * PIXEL), px(PIXEL));
                    window.paint_quad(fill(gpui::Bounds::new(origin, area), lit));
                }
            },
        )
        .size_full();
        div()
            .id(side.title())
            .flex()
            .flex_col()
            .items_center()
            .gap_3()
            .cursor_pointer()
            .rounded(px(14.))
            .reachable(&theme)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.side = side;
                cx.notify();
            }))
            .on_drop(cx.listener(move |this, paths: &ExternalPaths, _, cx| {
                if let Some(path) = paths.paths().first() {
                    this.side = side;
                    this.import(target, path.clone(), cx);
                }
            }))
            .child(
                div()
                    .p(px(9.))
                    .rounded(px(14.))
                    .bg(hsla(0.6, 0.15, 0.03, 1.))
                    .border_2()
                    .border_color(if selected {
                        theme.accent
                    } else if separate {
                        theme.border
                    } else {
                        theme.accent.opacity(0.35)
                    })
                    .shadow_md()
                    .child(
                        div()
                            .relative()
                            .w(px(SCREEN_WIDTH as f32 * PIXEL))
                            .h(px(SCREEN_HEIGHT as f32 * PIXEL))
                            .child(glass)
                            .when(count == 0 && !written, |screen| {
                                screen.child(
                                    div()
                                        .absolute()
                                        .inset_0()
                                        .flex()
                                        .flex_col()
                                        .items_center()
                                        .justify_center()
                                        .gap_2()
                                        .text_center()
                                        .text_size(px(11.5))
                                        .text_color(hsla(0., 0., 1., 0.5))
                                        .child(icon(Icon::Picture, 24., hsla(0., 0., 1., 0.4)))
                                        .child(t("Drop a GIF, picture or video")),
                                )
                            }),
                    ),
            )
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if selected { theme.text } else { theme.muted })
                    .child(t(side.title())),
            )
            .into_any_element()
    }

    fn simulation_bar(&self, cx: &Context<Self>) -> Option<Div> {
        let theme = self.theme;
        let motion = self.project.panels[self.side.index()].motion;
        let view = cx.entity();
        match motion {
            Motion::Always => None,
            Motion::Typing => Some(group(
                &theme,
                [setting(
                    "Simulate typing",
                    button(
                        &theme,
                        "sim-typing",
                        Some(Icon::Keyboard),
                        if self.sim_typing {
                            "Typing now"
                        } else {
                            "Idle (paused)"
                        },
                        if self.sim_typing {
                            ButtonKind::Primary
                        } else {
                            ButtonKind::Plain
                        },
                        cx.listener(|this, _, _, cx| {
                            this.sim_typing = !this.sim_typing;
                            cx.notify();
                        }),
                    ),
                )],
            )),
            Motion::WpmSpeed => {
                let wpm = self.sim_wpm;
                let wpm_slider = slider(
                    &theme,
                    "Simulate WPM",
                    f32::from(wpm) / 120.,
                    5. / 120.,
                    Vec::new(),
                    move |fraction, _, cx| {
                        let next = (fraction * 120.).round().clamp(0., 120.) as u8;
                        view.update(cx, |this, cx| {
                            this.sim_wpm = next;
                            cx.notify();
                        });
                    },
                );
                Some(group(
                    &theme,
                    [labelled(
                        &theme,
                        "Simulate WPM",
                        format!("{wpm} WPM"),
                        wpm_slider.into_any_element(),
                    )],
                ))
            }
            Motion::Reactive => Some(group(
                &theme,
                [setting(
                    "Simulate keypress",
                    button(
                        &theme,
                        "sim-keypress",
                        Some(Icon::Tap),
                        "Tap key (+1 frame)",
                        ButtonKind::Primary,
                        cx.listener(|this, _, _, cx| {
                            this.sim_reactive = this.sim_reactive.wrapping_add(1);
                            cx.notify();
                        }),
                    ),
                )],
            )),
        }
    }

    fn source_row(&self, cx: &Context<Self>) -> Div {
        let theme = self.theme;
        let side = self.source_side();
        let media = self.project.panels[side.index()].media.as_ref();
        let clip = self.clips[side.index()].as_ref();
        let detail = match (&self.problem, self.loading, media, clip) {
            (Some(problem), ..) => t(problem.clone()),
            (_, true, ..) => t("Reading the file…"),
            (_, _, Some(_), Some(clip)) if clip.pictures.len() == 1 => t("Still picture"),
            (_, _, Some(_), Some(clip)) => t(format!(
                "{} source frames · {:.1} s",
                clip.pictures.len(),
                clip.millis() as f32 / 1000.
            )),
            (_, _, Some(_), None) => t("The saved copy could not be read. Import it again."),
            _ => t("GIF, PNG, JPEG, WebP or video, up to 20 seconds"),
        };
        let title: SharedString = media.map_or_else(
            || t("No animation"),
            |media| {
                let name = Path::new(&media.name).file_stem().unwrap_or_default();
                plain_name(&name.to_string_lossy())
            },
        );
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .truncate()
                            .child(title),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(if self.problem.is_some() {
                                theme.danger
                            } else {
                                theme.muted
                            })
                            .child(detail),
                    ),
            )
            .child(button(
                &theme,
                "library",
                Some(Icon::Library),
                "Library",
                ButtonKind::Plain,
                cx.listener(|this, _, _, cx| this.browse(cx)),
            ))
            .when(media.is_some(), |row| {
                row.child(icon_button(
                    &theme,
                    "remove-media",
                    Icon::Trash,
                    theme.danger,
                    cx.listener(|this, _, _, cx| this.remove(cx)),
                ))
            })
    }

    fn look_slider(
        &self,
        label: &'static str,
        shown: String,
        (value, low, high): (f32, f32, f32),
        change: fn(&mut Look, f32),
        cx: &Context<Self>,
    ) -> Div {
        let view = cx.entity();
        let control = slider(
            &self.theme,
            label,
            (value - low) / (high - low),
            LOOK_STEP,
            Vec::new(),
            move |fraction, _, cx| {
                view.update(cx, |this, cx| {
                    this.restyle(|look| change(look, low + fraction * (high - low)), cx)
                })
            },
        );
        labelled(&self.theme, label, shown, control.into_any_element())
    }

    fn controls(&self, cx: &Context<Self>) -> Div {
        let theme = self.theme;
        let look = *self.look();
        let scalings = Scaling::ALL.map(|scaling| {
            tab(
                &theme,
                scaling.title(),
                scaling.title(),
                look.scaling == scaling,
                cx.listener(move |this, _, _, cx| this.restyle(|look| look.scaling = scaling, cx)),
            )
        });
        let parts = PARTS.map(|part| {
            let title = match part {
                1 => "Whole",
                2 => "Top half",
                _ => "Top third",
            };
            tab(
                &theme,
                title,
                title,
                look.part == part,
                cx.listener(move |this, _, _, cx| this.restyle(|look| look.part = part, cx)),
            )
        });
        let shadings = Shading::ALL.map(|shading| {
            tab(
                &theme,
                shading.title(),
                shading.title(),
                look.shading == shading,
                cx.listener(move |this, _, _, cx| this.restyle(|look| look.shading = shading, cx)),
            )
        });
        let turn = button(
            &theme,
            "turn",
            Some(Icon::Turn),
            format!("{}°", u16::from(look.quarter_turns) * 90),
            ButtonKind::Plain,
            cx.listener(|this, _, _, cx| {
                this.restyle(|look| look.quarter_turns = (look.quarter_turns + 1) % 4, cx)
            }),
        );
        let framing = [
            setting(
                "Size",
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(segmented(&theme, scalings))
                    .child(turn),
            ),
            self.look_slider(
                "Zoom",
                format!("{:.1}×", look.zoom),
                (look.zoom, 1., 4.),
                |look, value| look.zoom = value,
                cx,
            ),
            self.look_slider(
                "Horizontal",
                signed(look.horizontal),
                (look.horizontal, -1., 1.),
                |look, value| look.horizontal = value,
                cx,
            ),
            self.look_slider(
                "Vertical",
                signed(look.vertical),
                (look.vertical, -1., 1.),
                |look, value| look.vertical = value,
                cx,
            ),
        ];
        let mut tuning = vec![setting(
            "Fine tuning",
            toggle(
                &theme,
                "fine-tuning",
                self.fine_tuning,
                cx.listener(|this, _, _, cx| {
                    this.fine_tuning = !this.fine_tuning;
                    cx.notify();
                }),
            ),
        )];
        if self.fine_tuning {
            tuning.push(setting("Part of the file", segmented(&theme, parts)));
            tuning.extend(self.cut_rows(cx));
            tuning.extend([
                setting("Shading", segmented(&theme, shadings)),
                self.look_slider(
                    "Brightness",
                    signed(look.brightness),
                    (look.brightness, -1., 1.),
                    |look, value| look.brightness = value,
                    cx,
                ),
                self.look_slider(
                    "Contrast",
                    signed(look.contrast),
                    (look.contrast, -1., 1.),
                    |look, value| look.contrast = value,
                    cx,
                ),
                setting(
                    "Invert black and white",
                    toggle(
                        &theme,
                        "invert",
                        look.inverted,
                        cx.listener(|this, _, _, cx| {
                            this.restyle(|look| look.inverted = !look.inverted, cx)
                        }),
                    ),
                ),
            ]);
        }
        let changed = look != self.fresh_look();
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .h(px(32.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(section(&theme, "Framing"))
                    .when(changed, |header| {
                        header.child(button(
                            &theme,
                            "reset-look",
                            Some(Icon::Turn),
                            "Frame automatically",
                            ButtonKind::Plain,
                            cx.listener(|this, _, _, cx| {
                                let fresh = this.fresh_look();
                                this.restyle(|look| *look = fresh, cx)
                            }),
                        ))
                    }),
            )
            .child(group(&theme, framing))
            .child(
                div()
                    .h(px(26.))
                    .flex()
                    .items_end()
                    .child(section(&theme, "Movement and position")),
            )
            .child(group(&theme, self.room_rows(cx)))
            .child(div().h(px(4.)))
            .child(group(&theme, tuning))
    }

    fn playback(&self, cx: &Context<Self>) -> Div {
        let theme = self.theme;
        let length = self.length();
        let last = length.saturating_sub(1).max(1);
        let seconds = |frames: usize| frames as f32 / f32::from(self.project.frame_rate);
        let view = cx.entity();
        let scrubber = slider(
            &theme,
            "scrubber",
            self.position as f32 / last as f32,
            1. / last as f32,
            Vec::new(),
            move |fraction, _, cx| {
                view.update(cx, |this, cx| {
                    this.playing = false;
                    this.position =
                        (fraction * this.length().saturating_sub(1) as f32).round() as usize;
                    cx.notify();
                })
            },
        );
        let rates = FRAME_RATES.map(|rate| {
            tab(
                &theme,
                ("rate", rate as usize),
                format!("{rate} fps"),
                self.project.frame_rate == rate,
                cx.listener(move |this, _, _, cx| {
                    this.edit(|project| project.frame_rate = rate, cx)
                }),
            )
        });
        let stored: usize = self.frames.iter().map(Vec::len).sum();
        let kilobytes = (stored * FRAME_BYTES).div_ceil(1024);
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .id("play")
                            .flex_none()
                            .size(px(38.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .bg(theme.accent)
                            .cursor_pointer()
                            .hover(|style| style.opacity(0.85))
                            .reachable(&theme)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.playing = !this.playing;
                                cx.notify();
                            }))
                            .child(icon(
                                if self.playing {
                                    Icon::Pause
                                } else {
                                    Icon::Play
                                },
                                18.,
                                theme.on_accent,
                            )),
                    )
                    .child(scrubber),
            )
            .child(
                div()
                    .flex()
                    .justify_between()
                    .text_size(px(12.))
                    .text_color(theme.muted)
                    .child(format!(
                        "{:.1} / {:.1} s",
                        seconds(self.position),
                        seconds(length)
                    ))
                    .child(t(format!("{} KB on the keyboard", kilobytes))),
            )
            .child(segmented(
                &theme,
                rates.map(|rate| rate.flex_1().justify_center()),
            ))
    }

    fn cut_rows(&self, cx: &Context<Self>) -> [Div; 3] {
        let look = *self.look();
        [
            self.look_slider(
                "Start",
                format!("{}%", (look.start * 100.).round()),
                (look.start, 0., 1.),
                |look, value| look.start = value.min(look.end),
                cx,
            ),
            self.look_slider(
                "End",
                format!("{}%", (look.end * 100.).round()),
                (look.end, 0., 1.),
                |look, value| look.end = value.max(look.start),
                cx,
            ),
            self.look_slider(
                "Speed",
                format!("{:.2}×", look.speed),
                (look.speed.log2(), -2., 2.),
                |look, value| look.speed = value.exp2(),
                cx,
            ),
        ]
    }
}

impl Screens {
    fn motion_tabs(&self, cx: &Context<Self>) -> Div {
        let theme = self.theme;
        let motion = self.project.panels[self.side.index()].motion;
        segmented(
            &theme,
            Motion::ALL.map(|choice| {
                tab(
                    &theme,
                    choice.title(),
                    choice.title(),
                    motion == choice,
                    cx.listener(move |this, _, _, cx| this.set_motion(choice, cx)),
                )
            }),
        )
    }

    pub fn set_motion(&mut self, motion: Motion, cx: &mut Context<Self>) {
        let index = self.side.index();
        self.edit(|project| project.panels[index].motion = motion, cx);
    }

    pub fn toggle_item(&mut self, item: Item, cx: &mut Context<Self>) {
        let index = self.side.index();
        self.edit(|project| project.panels[index].caption.toggle(item), cx);
    }

    pub fn set_place(&mut self, place: Place, cx: &mut Context<Self>) {
        let index = self.side.index();
        self.edit(|project| project.panels[index].caption.place = place, cx);
    }

    pub fn show_layer_names(&mut self, names: Vec<String>, cx: &mut Context<Self>) {
        if self.loading {
            return;
        }
        let mut wanted = self.project.clone();
        for (layer, name) in names.iter().enumerate() {
            wanted.name_layer(layer, &ascii(name));
        }
        if self.layer_titles.as_ref() != Some(&names) {
            self.layer_titles = Some(names);
            cx.notify();
        }
        if wanted.layer_names != self.project.layer_names {
            self.edit(|project| project.layer_names = wanted.layer_names, cx);
        }
    }

    fn layer_title(&self, layer: usize) -> &str {
        let titles = self.layer_titles.as_ref();
        titles.map_or(&self.project.layer_names[layer], |titles| &titles[layer])
    }

    fn type_into(&mut self, field: Field, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let index = self.side.index();
        let (mut text, focus) = match field {
            Field::Message => (
                self.project.panels[index].caption.message().to_owned(),
                self.message_focus.clone(),
            ),
            Field::LayerName(layer) => (
                self.layer_title(layer).to_owned(),
                self.name_focus[layer].clone(),
            ),
        };
        let before = text.clone();
        if !MonoKeys::edit_text(
            &mut text,
            &focus,
            event,
            cx,
            matches!(field, Field::Message),
        ) {
            return;
        }
        cx.stop_propagation();
        if text == before {
            cx.notify();
            return;
        }
        match field {
            Field::Message => self.edit(
                |project| project.panels[index].caption.set_message(&text),
                cx,
            ),
            Field::LayerName(layer) => cx.emit(NameLayer {
                layer: layer as u8,
                name: text,
            }),
        };
    }

    fn sleep_row(&self, cx: &Context<Self>) -> Div {
        let shown = match self.project.sleep_seconds {
            NEVER_SLEEP => t("Never"),
            seconds => duration(seconds).into(),
        };
        let change = |longer: bool| {
            cx.listener(move |this: &mut Self, _: &ClickEvent, _, cx| {
                this.edit(|project| project.change_sleep(longer), cx)
            })
        };
        setting(
            "Screens off after",
            stepper(&self.theme, "sleep", 0, shown, change(false), change(true)),
        )
    }

    fn tools(&self, cx: &Context<Self>) -> Div {
        let theme = self.theme;
        let title = match self.tool {
            Tool::Animation => self.target_title(),
            Tool::Text if self.side == Side::Left => t("Left screen"),
            Tool::Text => t("Right screen"),
        };
        let tools = [(Tool::Animation, "Animation"), (Tool::Text, "Text")].map(|(tool, name)| {
            tab(
                &theme,
                name,
                name,
                self.tool == tool,
                cx.listener(move |this, _, _, cx| {
                    this.tool = tool;
                    cx.notify();
                }),
            )
        });
        div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_size(px(17.))
                    .font_weight(FontWeight::BOLD)
                    .child(title),
            )
            .child(segmented(&theme, tools))
    }

    pub fn show_only(&mut self, items: &[Item], cx: &mut Context<Self>) {
        let index = self.side.index();
        self.edit(|project| project.panels[index].caption.show_only(items), cx);
    }

    pub fn copy_text(&mut self, cx: &mut Context<Self>) {
        let index = self.side.index();
        self.edit(
            |project| {
                let (caption, room, custom) = {
                    let panel = &project.panels[index];
                    (panel.caption.clone(), panel.room, panel.custom)
                };
                let other = &mut project.panels[1 - index];
                (other.caption, other.room, other.custom) = (caption, room, custom);
            },
            cx,
        );
    }

    pub fn set_room(&mut self, room: Room, cx: &mut Context<Self>) {
        let index = self.side.index();
        self.edit(
            |project| {
                let panel = &mut project.panels[index];
                if room == Room::Custom && panel.room != Room::Custom {
                    panel.custom = panel.area();
                }
                panel.room = room;
            },
            cx,
        );
    }

    fn resize_picture(&mut self, change: impl FnOnce(&mut Area), cx: &mut Context<Self>) {
        let index = self.side.index();
        self.edit(
            |project| {
                let area = &mut project.panels[index].custom;
                change(area);
                *area = area.sanitized();
            },
            cx,
        );
    }

    fn room_rows(&self, cx: &Context<Self>) -> Vec<Div> {
        let theme = self.theme;
        let panel = &self.project.panels[self.side.index()];
        let tabs = Room::ALL.map(|room| {
            tab(
                &theme,
                room.title(),
                room.title(),
                panel.room == room,
                cx.listener(move |this, _, _, cx| this.set_room(room, cx)),
            )
        });
        let index = self.side.index();
        let view = cx.entity();
        let bright_pct = ((panel.brightness as f32 / 255.) * 100.).round() as u8;
        let bright_slider = slider(
            &theme,
            "OLED brightness",
            (panel.brightness as f32 - 25.).max(0.) / 230.,
            0.05,
            Vec::new(),
            move |fraction, _, cx| {
                let level = (25. + fraction * 230.).round().clamp(25., 255.) as u8;
                view.update(cx, |this, cx| {
                    this.edit(|project| project.panels[index].brightness = level, cx)
                });
            },
        );
        let mut rows = vec![
            setting("The animation moves", self.motion_tabs(cx)),
            setting("Picture position", segmented(&theme, tabs)),
            labelled(
                &theme,
                "Brightness",
                format!("{bright_pct}%"),
                bright_slider.into_any_element(),
            ),
            setting(
                "Invert OLED colors",
                toggle(
                    &theme,
                    "invert-oled",
                    panel.invert,
                    cx.listener(move |this, _, _, cx| {
                        this.edit(
                            |project| project.panels[index].invert = !project.panels[index].invert,
                            cx,
                        )
                    }),
                ),
            ),
            setting(
                "Burn-in protection",
                toggle(
                    &theme,
                    "burn-in",
                    panel.burn_in,
                    cx.listener(move |this, _, _, cx| {
                        this.edit(
                            |project| {
                                project.panels[index].burn_in = !project.panels[index].burn_in
                            },
                            cx,
                        )
                    }),
                ),
            ),
        ];
        if panel.room == Room::Custom {
            let pixels = |label: &'static str,
                          value: usize,
                          (low, high): (usize, usize),
                          change: fn(&mut Area, usize)| {
                let view = cx.entity();
                let range = (high - low) as f32;
                let control = slider(
                    &theme,
                    label,
                    (value - low) as f32 / range,
                    1. / range,
                    Vec::new(),
                    move |fraction, _, cx| {
                        let value = low + (fraction * range).round() as usize;
                        view.update(cx, |this, cx| {
                            this.resize_picture(|area| change(area, value), cx)
                        })
                    },
                );
                labelled(
                    &theme,
                    label,
                    format!("{value} px"),
                    control.into_any_element(),
                )
            };
            let area = panel.custom;
            rows.push(pixels(
                "Starts at",
                area.top,
                (0, SCREEN_HEIGHT - MIN_AREA),
                |area, top| area.top = top,
            ));
            rows.push(pixels(
                "Height",
                area.height,
                (MIN_AREA, SCREEN_HEIGHT),
                |area, height| area.height = height,
            ));
        }
        rows
    }

    fn item_row(&self, item: Item, can_rise: bool, cx: &Context<Self>) -> Div {
        let theme = self.theme;
        let shown = self.project.panels[self.side.index()].caption.shows(item);
        div()
            .flex()
            .items_center()
            .gap_3()
            .child(toggle(
                &theme,
                item.title(),
                shown,
                cx.listener(move |this, _, _, cx| this.toggle_item(item, cx)),
            ))
            .child(
                div()
                    .w(px(150.))
                    .flex_none()
                    .font_weight(FontWeight::MEDIUM)
                    .child(t(item.title())),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(12.))
                    .text_color(theme.muted)
                    .child(t(explanation(item))),
            )
            .when(can_rise, |row| {
                row.child(icon_button(
                    &theme,
                    ("raise", item as usize),
                    Icon::Up,
                    theme.muted,
                    cx.listener(move |this, _, _, cx| {
                        let index = this.side.index();
                        this.edit(|project| project.panels[index].caption.raise(item), cx)
                    }),
                ))
            })
    }

    fn text_tool(&self, window: &Window, cx: &Context<Self>) -> Div {
        let theme = self.theme;
        let caption = &self.project.panels[self.side.index()].caption;
        let quick = QUICK_TEXTS.map(|(title, items)| {
            chip(
                &theme,
                title,
                None,
                title,
                caption.items() == items,
                cx.listener(move |this, _, _, cx| this.show_only(items, cx)),
            )
        });
        let hidden = Item::ALL.into_iter().filter(|item| !caption.shows(*item));
        let items = caption.items().iter().copied().chain(hidden);
        let rows = items
            .enumerate()
            .map(|(index, item)| self.item_row(item, index > 0 && caption.shows(item), cx));
        let places = Place::ALL.map(|place| {
            tab(
                &theme,
                place.title(),
                place.title(),
                caption.place == place,
                cx.listener(move |this, _, _, cx| this.set_place(place, cx)),
            )
        });
        let named = self.project.has_layer_names();
        let names = (0..self.layers.min(LAYER_NAMES)).map(|layer| {
            text_field(
                &theme,
                ("layer-name", layer),
                &self.name_focus[layer],
                self.layer_title(layer),
                t(format!("Layer {layer}")),
                window,
                cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                    this.type_into(Field::LayerName(layer), event, cx)
                }),
            )
            .w(px(104.))
        });
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(section(&theme, "Quick presets"))
                            .child(button(
                                &theme,
                                "copy-text",
                                None,
                                "Copy to the other screen",
                                ButtonKind::Plain,
                                cx.listener(|this, _, _, cx| this.copy_text(cx)),
                            )),
                    )
                    .child(div().flex().flex_wrap().gap_2().children(quick)),
            )
            .child(group(&theme, rows))
            .when(caption.shows(Item::Message), |tool| {
                tool.child(text_field(
                    &theme,
                    "message",
                    &self.message_focus,
                    caption.message(),
                    t("Up to 15 letters, without accents"),
                    window,
                    cx.listener(|this, event: &KeyDownEvent, _, cx| {
                        this.type_into(Field::Message, event, cx)
                    }),
                ))
            })
            .child(group(
                &theme,
                [setting("Text position", segmented(&theme, places))]
                    .into_iter()
                    .chain(self.room_rows(cx)),
            ))
            .when(caption.shows(Item::Layer) && self.layer_titles.is_none(), |tool| {
                tool.child(
                    div()
                        .text_color(theme.muted)
                        .child(t("Connect the keyboard to name its layers.")),
                )
            })
            .when(caption.shows(Item::Layer) && self.layer_titles.is_some(), |tool| {
                tool.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(section(&theme, "Layer names"))
                        .child(button(
                            &theme,
                            "number-layers",
                            None,
                            if named {
                                "Clear names"
                            } else {
                                "Use L0, L1, L2…"
                            },
                            ButtonKind::Plain,
                            cx.listener(move |_, _, _, cx| {
                                cx.emit(NumberLayers { clears: named })
                            }),
                        )),
                )
                .child(div().flex().flex_wrap().gap_2().children(names))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.muted)
                        .child(t("The screen shows the first 5 letters, without accents. A layer without a name shows nothing.")),
                )
            })
            .when(caption.shows(Item::Pomodoro), |tool| {
                let active = self.pomodoro_text();
                tool.child(group(
                    &theme,
                    [setting(
                        "Pomodoro timer",
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .when_some(active, |row, label| {
                                row.child(
                                    div()
                                        .text_size(px(12.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.accent)
                                        .child(label),
                                )
                            })
                            .child(button(
                                &theme,
                                "pomo-25",
                                None,
                                "25m",
                                ButtonKind::Plain,
                                cx.listener(|this, _, _, cx| this.start_pomodoro(25, false, cx)),
                            ))
                            .child(button(
                                &theme,
                                "pomo-5",
                                None,
                                "5m",
                                ButtonKind::Plain,
                                cx.listener(|this, _, _, cx| this.start_pomodoro(5, true, cx)),
                            ))
                            .when(self.pomodoro_ends.is_some(), |row| {
                                row.child(button(
                                    &theme,
                                    "pomo-stop",
                                    None,
                                    "Stop",
                                    ButtonKind::Plain,
                                    cx.listener(|this, _, _, cx| this.stop_pomodoro(cx)),
                                ))
                            }),
                    )],
                ))
            })
            .when(caption.needs_the_mac(), |tool| {
                tool.child(
                    div()
                        .text_color(theme.muted)
                        .child(t("Battery and clock update while MonoKeys is open.")),
                )
            })
    }
}

impl Render for Screens {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(gallery) = &self.gallery {
            return self.library_page(gallery, window, cx).into_any_element();
        }
        let theme = self.theme;
        div()
            .id("screens")
            .size_full()
            .scrolls_to_focus("screens")
            .p_6()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_between()
                    .child(heading(
                        &theme,
                        "Screens",
                        "Prepared on this Mac, then sent to the keyboard",
                    ))
                    .child(div().flex_none().child(button(
                        &theme,
                        "send-screens",
                        Some(Icon::Export),
                        "Send to Keyboard…",
                        ButtonKind::Primary,
                        cx.listener(|_, _, _, cx| cx.emit(SendToKeyboard)),
                    ))),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .gap_4()
                    .child(
                        card(&theme)
                            .flex_none()
                            .flex()
                            .flex_col()
                            .gap_4()
                            .w(px(400.))
                            .child(self.arrangement_tabs(cx))
                            .child(
                                div()
                                    .flex()
                                    .items_start()
                                    .justify_center()
                                    .gap_8()
                                    .children(Side::ALL.map(|side| self.screen(side, cx))),
                            )
                            .child(self.playback(cx))
                            .children(self.simulation_bar(cx))
                            .child(group(&theme, [self.sleep_row(cx)])),
                    )
                    .child(
                        card(&theme)
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_4()
                            .child(self.tools(cx))
                            .map(|panel| match self.tool {
                                Tool::Animation => panel
                                    .child(group(&theme, [self.source_row(cx)]))
                                    .child(self.controls(cx)),
                                Tool::Text => panel.child(self.text_tool(window, cx)),
                            }),
                    ),
            )
            .into_any_element()
    }
}
