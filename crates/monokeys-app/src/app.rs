use crate::i18n::t;
use crate::{
    animations::ANIMATIONS,
    glass, i18n,
    icons::{Icon, icon},
    installer::Installer,
    layers::tint_color,
    mac_apps::Apps,
    navigation::{FocusNext, FocusPrevious, Navigable, reveal_focus},
    picker::Shelf,
    saved::{ProfileQuestion, SavedEntry, SavedKind},
    screens::{
        Delivery, NameLayer, NumberLayers, RemoveFromLibrary, RenameInLibrary, Screens,
        SendToKeyboard,
    },
    sheet::{Sheet, SheetLayer},
    tester::Tester,
    theme::Theme,
};
use gpui::{
    AnimationExt, AnyElement, Context, Entity, FocusHandle, FontWeight, KeyDownEvent, MouseButton,
    NativeView, PathPromptOptions, Pixels, SharedString, SpringAnimation, Task, Window, actions,
    div, prelude::*, px,
};
use monokeys_core::{
    adapters::{
        backup::{self, FileBackupStore},
        boot_drive::MountedBootDrives,
        gif_cities::GifCities,
        hid::HidTransport,
        library::FolderLibrary,
        mac_status,
        media::FileDecoder,
        preferences::{Language, PreferenceStore, Preferences},
        profiles::ProfileStore,
        screen_store::FileScreenStore,
        stats::{StatsStore, TypingStats},
        vial::VialKeyboard,
    },
    domain::{
        caption::{HostStatus, padded},
        keycode::{Category, Keycode},
        layout::Control,
        lighting::Family,
        port::{BootDrives, DeviceError, DeviceInfo, UnlockProgress},
        screen::ScreenStatus,
        snapshot::{AppName, LayerLabel, Lighting},
    },
    usecase::{
        broadcast::{Broadcast, BroadcastError},
        editor::{Editor, Slot},
        session::{Session, SessionError},
        studio::Studio,
    },
};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    mem::{Discriminant, discriminant},
    path::PathBuf,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicU8, Ordering},
    },
    time::Duration,
};

actions!(
    monokeys,
    [
        Quit,
        ApplyChanges,
        Undo,
        Redo,
        ImportBackup,
        ExportBackup,
        DismissOverlay
    ]
);

pub const SIDEBAR_WIDTH: f32 = 208.;
const NAV_ITEM_HEIGHT: f32 = 36.;
const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);
pub const MAX_LAYERS: u8 = 16;
pub const FIRST_LAYERS: u8 = 4;
const MOST_STOPS: usize = 1024;
const HOST_INTERVAL: Duration = Duration::from_secs(10);
const WATCH_INTERVAL: Duration = Duration::from_secs(2);
const UNLOCK_POLL_INTERVAL: Duration = Duration::from_millis(120);
const PREVIEW_IDLE: Duration = Duration::from_millis(200);
const PREVIEW_FRAME: Duration = Duration::from_millis(40);
pub const MAX_LOOKS: usize = 8;
const TOAST_DURATION: Duration = Duration::from_secs(4);
pub const UNLOCK_STEPS: u8 = 50;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Keys,
    Macros,
    Combos,
    TapDance,
    Lighting,
    Screens,
    Settings,
}

impl Page {
    const ALL: [Page; 7] = [
        Page::Keys,
        Page::Macros,
        Page::Combos,
        Page::TapDance,
        Page::Lighting,
        Page::Screens,
        Page::Settings,
    ];

    fn title(self) -> &'static str {
        match self {
            Page::Keys => "Keys",
            Page::Macros => "Macros",
            Page::Combos => "Combos",
            Page::TapDance => "Tap Dance",
            Page::Lighting => "Lighting",
            Page::Screens => "Screens",
            Page::Settings => "Settings",
        }
    }

    fn icon(self) -> Icon {
        match self {
            Page::Keys => Icon::Keyboard,
            Page::Macros => Icon::Macros,
            Page::Combos => Icon::Combos,
            Page::TapDance => Icon::Tap,
            Page::Lighting => Icon::Lighting,
            Page::Screens => Icon::Screens,
            Page::Settings => Icon::Settings,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Hold {
    None,
    Layer(u8),
    Mods(u8),
}

pub enum Overlay {
    Confirm,
    Install,
    ConfirmScreens(Box<Delivery>),
    RemoveAnimation(RemoveFromLibrary),
    RenameAnimation(RenameInLibrary),
    RemoveLook(usize),
    Layer(u8),
    Saved(SavedKind),
    ProfileQuestion(ProfileQuestion),
    Tester,
    Sheet,
    Unlock {
        keys: Vec<(u8, u8)>,
        started: bool,
        remaining: u8,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum UnlockReason {
    Apply,
    Test,
}

pub struct Health {
    pub screens: [Option<ScreenStatus>; 2],
    pub backups: usize,
}

pub enum Link {
    Searching,
    Ready,
    Failed(SharedString),
}

#[derive(Clone)]
pub struct Toast {
    pub id: usize,
    pub message: SharedString,
    pub failed: bool,
}

type SharedSession = Arc<Mutex<Option<Session>>>;
pub type Connector = Arc<dyn Fn() -> Result<Session, SessionError> + Send + Sync>;

pub struct Platform {
    pub drives: Arc<dyn BootDrives>,
    pub host: Arc<dyn Fn() -> HostStatus + Send + Sync>,
    pub preferences: PreferenceStore,
    pub backups: PathBuf,
    pub profiles: ProfileStore,
    pub apps: Apps,
}

pub struct MonoKeys {
    pub theme: Theme,
    pub page: Page,
    pub layer: u8,
    pub slot: Option<Slot>,
    pub category: Category,
    pub hold: Hold,
    pub search: String,
    pub search_focus: FocusHandle,
    pub text_focus: FocusHandle,
    pub rename_focus: FocusHandle,
    pub overlay_focus: FocusHandle,
    shown_overlay: Option<Discriminant<Overlay>>,
    focus_before_overlay: Option<FocusHandle>,
    pub entry: usize,
    pub placing: Option<Keycode>,
    pub guide: bool,
    pub hovered_effect: Option<Family>,
    pub light_limit: u8,
    pub health: Option<Health>,
    pub backups: PathBuf,
    pub looks: Vec<Lighting>,
    pub shelf: RefCell<Option<Shelf>>,
    pub info: Option<DeviceInfo>,
    pub editor: Option<Editor>,
    pub overlay: Option<Overlay>,
    pub link: Link,
    pub busy: bool,
    pub toast: Option<Toast>,
    pub sending: Option<Arc<AtomicU8>>,
    pub installer: Installer,
    pub screens: Entity<Screens>,
    pub(crate) opened_layers: u8,
    pub layer_focus: FocusHandle,
    pub profile_focus: FocusHandle,
    pub profile_name: String,
    pub profile_include_screens: bool,
    pub profiles: ProfileStore,
    pub heatmap: bool,
    pub stats: TypingStats,
    pub stats_store: StatsStore,
    pub saved: Option<Vec<SavedEntry>>,
    pub expanded: Option<usize>,
    pub tester: Tester,
    pub unlock_reason: UnlockReason,
    pub labels: BTreeMap<u64, Vec<LayerLabel>>,
    pub choosing_apps: Option<Vec<AppName>>,
    pub(crate) apps: Apps,
    pub preview_clock: f32,
    root_focus: FocusHandle,
    toast_count: usize,
    pub(crate) session: SharedSession,
    backdrop: Option<NativeView>,
    lighting_in_flight: bool,
    host: Arc<dyn Fn() -> HostStatus + Send + Sync>,
    preferences: PreferenceStore,
    _watcher: Task<()>,
    _reporter: Task<()>,
    _follower: Task<()>,
    preview_task: Option<Task<()>>,
    unlock_task: Option<Task<()>>,
}

pub(crate) fn with_session<R>(
    session: &SharedSession,
    action: impl FnOnce(&mut Session) -> Result<R, SessionError>,
) -> Result<R, SessionError> {
    match session
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .as_mut()
    {
        Some(session) => action(session),
        None => Err(DeviceError::NotFound.into()),
    }
}

pub fn connect() -> Result<Session, SessionError> {
    let keyboard = VialKeyboard::new(HidTransport::connect()?);
    let backups = FileBackupStore::new(FileBackupStore::default_directory());
    Session::open(Box::new(keyboard), Box::new(backups))
}

pub fn studio() -> Studio {
    let store = FileScreenStore::new(FileScreenStore::default_directory());
    let library = FolderLibrary::new(FolderLibrary::default_folder(), ANIMATIONS);
    Studio::new(
        Box::new(FileDecoder),
        Box::new(store),
        Box::new(library),
        Box::new(GifCities),
    )
}

pub fn platform() -> Platform {
    Platform {
        drives: Arc::new(MountedBootDrives::default()),
        host: Arc::new(mac_status::read),
        preferences: PreferenceStore::new(PreferenceStore::default_path()),
        backups: FileBackupStore::default_directory(),
        profiles: ProfileStore::new(ProfileStore::default_directory()),
        apps: Apps::default(),
    }
}

impl MonoKeys {
    pub fn new(
        connector: Connector,
        studio: Arc<Studio>,
        platform: Platform,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe_window_appearance(window, |this, window, cx| {
            this.theme = Theme::of(window.appearance());
            cx.notify();
        })
        .detach();
        cx.on_focus_lost(window, |this, window, cx| {
            let target = if this.overlay.is_some() {
                &this.overlay_focus
            } else {
                &this.root_focus
            };
            window.focus(target, cx);
        })
        .detach();
        let saved = platform.preferences.load();
        i18n::set_language(saved.language);
        let root_focus = cx.focus_handle();
        window.focus(&root_focus, cx);
        let theme = Theme::of(window.appearance());
        let screens = cx.new(|cx| Screens::new(studio, theme, cx));
        cx.subscribe(&screens, |this, _, asked: &RemoveFromLibrary, cx| {
            this.overlay = Some(Overlay::RemoveAnimation(RemoveFromLibrary {
                name: asked.name.clone(),
                path: asked.path.clone(),
            }));
            cx.notify();
        })
        .detach();
        cx.subscribe(&screens, |this, _, asked: &RenameInLibrary, cx| {
            crate::text_input::select_all(&this.rename_focus, &asked.name);
            this.overlay = Some(Overlay::RenameAnimation(RenameInLibrary {
                name: asked.name.clone(),
                path: asked.path.clone(),
            }));
            cx.notify();
        })
        .detach();
        cx.subscribe(&screens, |this, _, _: &SendToKeyboard, cx| {
            this.request_send_screens(cx)
        })
        .detach();
        cx.subscribe(&screens, |this, _, asked: &NameLayer, cx| {
            this.name_layer(asked, cx)
        })
        .detach();
        cx.subscribe(&screens, |this, _, asked: &NumberLayers, cx| {
            this.number_layers(asked, cx)
        })
        .detach();
        cx.observe(&screens, |this, _, cx| this.follow_names(cx))
            .detach();
        cx.on_app_quit(|this, _| {
            let session = this.is_testing().then(|| this.session.clone());
            async move {
                if let Some(session) = session {
                    with_session(&session, Session::lock).ok();
                }
            }
        })
        .detach();
        Self {
            theme,
            page: Page::Keys,
            layer: 0,
            slot: None,
            category: Category::Basic,
            hold: Hold::None,
            search: String::new(),
            search_focus: cx.focus_handle(),
            text_focus: cx.focus_handle(),
            rename_focus: cx.focus_handle(),
            overlay_focus: cx.focus_handle(),
            shown_overlay: None,
            focus_before_overlay: None,
            entry: 0,
            placing: None,
            guide: false,
            hovered_effect: None,
            light_limit: u8::MAX,
            health: None,
            backups: platform.backups,
            looks: saved.looks,
            shelf: RefCell::default(),
            info: None,
            editor: None,
            overlay: None,
            link: Link::Searching,
            busy: false,
            toast: None,
            sending: None,
            installer: Installer::new(platform.drives),
            screens,
            opened_layers: FIRST_LAYERS,
            layer_focus: cx.focus_handle(),
            profile_focus: cx.focus_handle(),
            profile_name: String::new(),
            profile_include_screens: true,
            profiles: platform.profiles,
            heatmap: false,
            stats: StatsStore::new(StatsStore::default_path()).load(),
            stats_store: StatsStore::new(StatsStore::default_path()),
            saved: None,
            expanded: None,
            tester: Tester::default(),
            unlock_reason: UnlockReason::Apply,
            labels: saved.labels,
            choosing_apps: None,
            apps: platform.apps,
            preview_clock: 0.,
            preview_task: None,
            root_focus,
            toast_count: 0,
            session: Arc::default(),
            backdrop: glass::backdrop(window, cx),
            lighting_in_flight: false,
            host: platform.host,
            preferences: platform.preferences,
            _watcher: Self::watch(connector, cx),
            _reporter: Self::report_host(cx),
            _follower: Self::follow_apps(cx),
            unlock_task: None,
        }
    }

    fn watch(connector: Connector, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            loop {
                let Ok((session, idle, connected)) = this.read_with(cx, |this, _| {
                    let idle = !this.busy && this.unlock_task.is_none();
                    (this.session.clone(), idle, matches!(this.link, Link::Ready))
                }) else {
                    return;
                };
                if idle {
                    let connector = connector.clone();
                    let outcome = cx
                        .background_executor()
                        .spawn(async move {
                            let mut guard = session.lock().unwrap_or_else(PoisonError::into_inner);
                            if connected && guard.as_mut().is_some_and(Session::is_alive) {
                                return None;
                            }
                            *guard = None;
                            Some(connector().map(|session| {
                                let loaded = (session.info().clone(), session.current().clone());
                                *guard = Some(session);
                                loaded
                            }))
                        })
                        .await;
                    let updated = this.update(cx, |this, cx| {
                        match outcome {
                            None => return,
                            Some(Ok((info, mut snapshot))) => {
                                if let Some(labels) = this.labels.get(&info.uid) {
                                    snapshot.labels.clone_from(labels);
                                }
                                match this.editor.as_mut() {
                                    Some(editor) => editor.reconnected(snapshot),
                                    None => this.editor = Some(Editor::new(snapshot)),
                                }
                                this.layer = this.layer.min(info.layers.saturating_sub(1));
                                this.info = Some(info);
                                this.link = Link::Ready;
                                this.follow_names(cx);
                            }
                            Some(Err(SessionError::Device(DeviceError::NotFound))) => {
                                this.link = Link::Searching;
                            }
                            Some(Err(error)) => this.link = Link::Failed(error.to_string().into()),
                        }
                        cx.notify();
                    });
                    if updated.is_err() {
                        return;
                    }
                }
                cx.background_executor().timer(WATCH_INTERVAL).await;
            }
        })
    }

    fn report_host(cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            loop {
                let Ok((needed, ready, host, session, pomodoro)) =
                    this.read_with(cx, |this, cx| {
                        let screens = this.screens.read(cx);
                        (
                            screens.project.needs_the_mac(),
                            !this.busy && matches!(this.link, Link::Ready),
                            this.host.clone(),
                            this.session.clone(),
                            screens.pomodoro_text(),
                        )
                    })
                else {
                    return;
                };
                if needed {
                    let texts = cx
                        .background_executor()
                        .spawn(async move {
                            let mut texts = host().texts();
                            if let Some(pomo) = pomodoro {
                                texts[4] = padded(&pomo);
                            }
                            if ready {
                                with_session(&session, |session| {
                                    session.send_screen_values(&texts)
                                })
                                .ok();
                            }
                            texts
                        })
                        .await;
                    this.update(cx, |this, cx| {
                        this.screens.update(cx, |screens, cx| {
                            screens.host = Some(texts);
                            cx.notify();
                        })
                    })
                    .ok();
                }
                cx.background_executor().timer(HOST_INTERVAL).await;
            }
        })
    }

    pub fn is_ready(&self) -> bool {
        matches!(self.link, Link::Ready)
    }

    pub fn unlock_is_running(&self) -> bool {
        self.unlock_task.is_some()
    }

    pub fn visible_layers(&self) -> u8 {
        let available = self.info.as_ref().map_or(0, |info| info.layers);
        let used = self
            .editor
            .as_ref()
            .map_or(0, |editor| editor.used_layers() as u8);
        used.max(self.opened_layers).min(available)
    }

    pub fn add_layer(&mut self, cx: &mut Context<Self>) {
        let available = self.info.as_ref().map_or(0, |info| info.layers);
        let visible = self.visible_layers();
        if visible < available {
            self.opened_layers = visible + 1;
            self.layer = visible;
            self.slot = None;
        } else if available < MAX_LAYERS {
            self.notify_user(
                "This keyboard's firmware only has these layers. Install the newest one for up to 16.",
                false,
                cx,
            );
            self.open_installer(cx);
        }
        cx.notify();
    }

    pub fn can_remove_layer(&self, layer: u8) -> bool {
        !self.busy && (FIRST_LAYERS..self.visible_layers()).contains(&layer)
    }

    pub fn remove_layer(&mut self, layer: u8, cx: &mut Context<Self>) {
        if !self.can_remove_layer(layer) {
            return;
        }
        let visible = self.visible_layers();
        let Some(editor) = self.editor.as_mut() else {
            return;
        };
        let before = editor.draft().clone();
        editor.edit(|draft| draft.remove_layer(layer));
        let message = if *editor.draft() == before {
            format!("Layer {layer} removed")
        } else {
            format!("Layer {layer} removed. ⌘Z brings it back")
        };
        self.opened_layers = visible - 1;
        if self.layer > layer || self.layer == visible - 1 {
            self.layer -= 1;
        }
        self.slot = None;
        self.keep_labels(cx);
        self.notify_user(message, false, cx);
        cx.notify();
    }

    pub fn set_language(&mut self, language: Language, cx: &mut Context<Self>) {
        i18n::set_language(language);
        cx.set_menus(crate::menus());
        self.screens.update(cx, |_, cx| cx.notify());
        self.save_preferences(cx);
        cx.notify();
    }

    pub fn save_preferences(&mut self, cx: &mut Context<Self>) {
        let preferences = Preferences {
            language: i18n::language(),
            looks: self.looks.clone(),
            labels: self.labels.clone(),
        };
        if let Err(error) = self.preferences.save(&preferences) {
            self.notify_user(
                format!("The preferences could not be saved: {error}"),
                true,
                cx,
            );
        }
    }

    pub fn save_look(&mut self, cx: &mut Context<Self>) {
        let Some(light) = self.editor.as_ref().map(|editor| editor.draft().lighting) else {
            return;
        };
        if self.looks.len() < MAX_LOOKS && !self.looks.contains(&light) {
            self.looks.push(light);
            self.save_preferences(cx);
        }
        cx.notify();
    }

    pub fn remove_look(&mut self, cx: &mut Context<Self>) {
        if let Some(Overlay::RemoveLook(index)) = self.overlay.take()
            && index < self.looks.len()
        {
            self.looks.remove(index);
            self.save_preferences(cx);
        }
        cx.notify();
    }

    pub fn refresh_health(&mut self, cx: &mut Context<Self>) {
        let (session, folder) = (self.session.clone(), self.backups.clone());
        cx.spawn(async move |this, cx| {
            let health = cx
                .background_executor()
                .spawn(async move {
                    let screens = with_session(&session, |session| Ok(session.screens()));
                    Health {
                        screens: screens.unwrap_or_default(),
                        backups: backup::count(&folder),
                    }
                })
                .await;
            this.update(cx, |this, cx| {
                this.health = Some(health);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn device_labels(&self) -> Vec<LayerLabel> {
        let device = self.editor.as_ref().map(Editor::device);
        device.map_or_else(Vec::new, |device| device.labels.clone())
    }

    pub fn back_up(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.busy = true;
        let session = self.session.clone();
        let labels = self.device_labels();
        cx.spawn(async move |this, cx| {
            let saved = cx
                .background_executor()
                .spawn(async move {
                    with_session(&session, |session| {
                        session.set_labels(labels);
                        session.back_up()
                    })
                })
                .await;
            this.update(cx, |this, cx| {
                this.busy = false;
                match saved {
                    Ok(_) => this.notify_user("Backup saved.", false, cx),
                    Err(error) => this.notify_user(error.to_string(), true, cx),
                }
                this.refresh_health(cx);
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    pub fn start_placing(&mut self, code: Keycode, cx: &mut Context<Self>) {
        self.go_to(Page::Keys, cx);
        self.slot = None;
        self.placing = Some(code);
        cx.notify();
    }

    pub fn press_key(&mut self, slot: Slot, cx: &mut Context<Self>) {
        if let (Some(code), Some(editor)) = (self.placing.take(), self.editor.as_mut()) {
            editor.assign(slot, code);
        }
        self.select(slot, cx);
    }

    pub fn notify_user(
        &mut self,
        message: impl Into<SharedString>,
        failed: bool,
        cx: &mut Context<Self>,
    ) {
        self.toast_count += 1;
        let id = self.toast_count;
        self.toast = Some(Toast {
            id,
            message: t(message),
            failed,
        });
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(TOAST_DURATION).await;
            this.update(cx, |this, cx| {
                if this.toast.as_ref().is_some_and(|toast| toast.id == id) {
                    this.toast = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    pub fn go_to(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.page != page {
            self.page = page;
            self.slot = None;
            self.entry = 0;
            self.hold = Hold::None;
            self.placing = None;
            self.guide = false;
            self.hovered_effect = None;
            self.search.clear();
            if page == Page::Settings {
                self.refresh_health(cx);
            }
            self.preview_task = (page == Page::Lighting).then(|| Self::animate_preview(cx));
            self.screens.update(cx, |screens, cx| {
                screens.set_visible(page == Page::Screens, cx)
            });
            cx.notify();
        }
    }

    fn shows_moving_light(&self) -> bool {
        let current = self
            .editor
            .as_ref()
            .and_then(|editor| Family::of(editor.draft().lighting.effect));
        [current, self.hovered_effect]
            .into_iter()
            .flatten()
            .any(Family::moves)
    }

    fn animate_preview(cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            loop {
                let Ok(wait) = this.update(cx, |this, cx| {
                    if !this.shows_moving_light() || cx.active_window().is_none() {
                        return PREVIEW_IDLE;
                    }
                    this.preview_clock += PREVIEW_FRAME.as_secs_f32();
                    cx.notify();
                    PREVIEW_FRAME
                }) else {
                    return;
                };
                cx.background_executor().timer(wait).await;
            }
        })
    }

    pub fn select(&mut self, slot: Slot, cx: &mut Context<Self>) {
        self.slot = Some(slot);
        let code = self.editor.as_ref().and_then(|editor| editor.code_at(slot));
        self.hold = match code.map(|code| code.0) {
            Some(code @ 0x2000..=0x3FFF) => Hold::Mods(((code >> 8) & 0x1F) as u8),
            Some(code @ 0x4000..=0x4FFF) => Hold::Layer(((code >> 8) & 0x0F) as u8),
            _ => Hold::None,
        };
        cx.notify();
    }

    pub fn combine(&self, code: Keycode) -> Keycode {
        if code.0 < 0x04 {
            return code;
        }
        match self.hold {
            Hold::None => Some(code),
            Hold::Layer(layer) => code.layer_tap(layer),
            Hold::Mods(mods) => code.mod_tap(mods),
        }
        .unwrap_or(code)
    }

    pub fn assign(&mut self, code: Keycode, cx: &mut Context<Self>) {
        let code = self.combine(code);
        if let (Some(slot), Some(editor)) = (self.slot, self.editor.as_mut()) {
            editor.assign(slot, code);
            cx.notify();
        }
    }

    pub fn set_hold(&mut self, hold: Hold, cx: &mut Context<Self>) {
        self.hold = hold;
        let current = self
            .slot
            .and_then(|slot| self.editor.as_ref()?.code_at(slot))
            .map(|code| match code.0 {
                0x2000..=0x4FFF => Keycode(code.0 & 0xFF),
                _ => code,
            });
        if let Some(code) = current.filter(|code| (0x04..=0xFF).contains(&code.0)) {
            self.assign(code, cx);
        }
        cx.notify();
    }

    pub fn request_apply(&mut self, cx: &mut Context<Self>) {
        let pending = self
            .editor
            .as_ref()
            .is_some_and(|editor| !editor.changes().is_empty());
        if pending && !self.busy && self.overlay.is_none() && matches!(self.link, Link::Ready) {
            self.overlay = Some(Overlay::Confirm);
            cx.notify();
        }
    }

    pub fn apply(&mut self, cx: &mut Context<Self>) {
        let Some(target) = self.editor.as_ref().map(|editor| editor.draft().clone()) else {
            return;
        };
        self.busy = true;
        self.overlay = None;
        cx.notify();
        let labels = self.device_labels();
        let session = self.session.clone();
        cx.spawn(async move |this, cx| {
            let (outcome, keys) = cx
                .background_executor()
                .spawn(async move {
                    let outcome = with_session(&session, |session| {
                        session.set_labels(labels);
                        session.apply(&target)
                    });
                    let keys = matches!(outcome, Err(SessionError::Locked))
                        .then(|| with_session(&session, Session::unlock_status).ok())
                        .flatten();
                    (outcome, keys)
                })
                .await;
            this.update(cx, |this, cx| {
                this.busy = false;
                match (outcome, keys) {
                    (Ok(applied), _) => {
                        if let Some(editor) = this.editor.as_mut() {
                            editor.applied(applied.snapshot);
                        }
                        this.keep_labels(cx);
                        this.notify_user("Saved to the keyboard. A backup was kept.", false, cx);
                    }
                    (Err(SessionError::Locked), Some(status)) => {
                        this.unlock_reason = UnlockReason::Apply;
                        this.overlay = Some(Overlay::Unlock {
                            keys: status.keys,
                            started: false,
                            remaining: UNLOCK_STEPS,
                        });
                    }
                    (Err(error), _) => this.notify_user(error.to_string(), true, cx),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn request_send_screens(&mut self, cx: &mut Context<Self>) {
        if self.busy || self.overlay.is_some() {
            return;
        }
        if !matches!(self.link, Link::Ready) {
            self.notify_user("Connect the keyboard first.", true, cx);
            return;
        }
        let screens = self.screens.read(cx);
        if !screens.is_settled() {
            return;
        }
        let delivery = screens.delivery();
        let settings = delivery.settings.clone();
        self.busy = true;
        let session = self.session.clone();
        cx.spawn(async move |this, cx| {
            let ready =
                cx.background_executor()
                    .spawn(async move {
                        with_session(&session, |session| session.check_screens(&settings))
                    })
                    .await;
            this.update(cx, |this, cx| {
                this.busy = false;
                match ready {
                    Ok(()) => this.overlay = Some(Overlay::ConfirmScreens(Box::new(delivery))),
                    Err(SessionError::Screens(
                        BroadcastError::Unsupported | BroadcastError::Outdated,
                    )) => this.open_installer(cx),
                    Err(error) => this.notify_user(error.to_string(), true, cx),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    pub fn remove_animation(&mut self, cx: &mut Context<Self>) {
        if let Some(Overlay::RemoveAnimation(animation)) = self.overlay.take() {
            self.screens.update(cx, |screens, cx| {
                screens.remove_from_library(animation.path, cx)
            });
        }
        cx.notify();
    }

    pub fn confirm_rename(&mut self, cx: &mut Context<Self>) {
        if let Some(Overlay::RenameAnimation(animation)) = self.overlay.take() {
            self.screens.update(cx, |screens, cx| {
                screens.rename_in_library(animation.path, animation.name, cx)
            });
        }
        cx.notify();
    }

    pub fn send_screens(&mut self, cx: &mut Context<Self>) {
        let Some(Overlay::ConfirmScreens(delivery)) = self.overlay.take() else {
            return;
        };
        let percent = Arc::new(AtomicU8::new(0));
        self.busy = true;
        self.sending = Some(percent.clone());
        let host = self.host.clone();
        let session = self.session.clone();
        cx.spawn(async move |this, cx| {
            let sent = cx
                .background_executor()
                .spawn(async move {
                    with_session(&session, |session| {
                        let broadcast = Broadcast {
                            animations: &delivery.frames,
                            rate: delivery.rate,
                            settings: &delivery.settings,
                        };
                        session.send_screens(&broadcast, |done| {
                            percent.store((done * 100.) as u8, Ordering::Relaxed)
                        })?;
                        if delivery.needs_the_mac {
                            session.send_screen_values(&host().texts())?;
                        }
                        Ok(())
                    })
                })
                .await;
            this.update(cx, |this, cx| {
                this.busy = false;
                this.sending = None;
                match sent {
                    Ok(()) => this.notify_user("The screens are updated.", false, cx),
                    Err(error) => this.notify_user(error.to_string(), true, cx),
                }
            })
            .ok();
        })
        .detach();
        cx.spawn(async move |this, cx| {
            while let Ok(true) = this.update(cx, |this, cx| {
                cx.notify();
                this.sending.is_some()
            }) {
                cx.background_executor().timer(PROGRESS_INTERVAL).await;
            }
        })
        .detach();
    }

    pub fn start_unlock(&mut self, cx: &mut Context<Self>) {
        if let Some(Overlay::Unlock { started, .. }) = self.overlay.as_mut() {
            *started = true;
        }
        let session = self.session.clone();
        self.unlock_task = Some(cx.spawn(async move |this, cx| {
            let mut begun = false;
            loop {
                let session = session.clone();
                let start = !begun;
                begun = true;
                let progress: Result<UnlockProgress, SessionError> = cx
                    .background_executor()
                    .spawn(async move {
                        with_session(&session, |session| {
                            if start {
                                session.start_unlock()?;
                            }
                            session.poll_unlock()
                        })
                    })
                    .await;
                let finished = this.update(cx, |this, cx| {
                    cx.notify();
                    match progress {
                        Ok(progress) if progress.unlocked => {
                            this.unlock_task = None;
                            match this.unlock_reason {
                                UnlockReason::Apply => this.apply(cx),
                                UnlockReason::Test => this.start_testing(cx),
                            }
                            true
                        }
                        Ok(progress) => {
                            if let Some(Overlay::Unlock { remaining, .. }) = this.overlay.as_mut() {
                                *remaining = progress.remaining;
                            }
                            false
                        }
                        Err(error) => {
                            this.unlock_task = None;
                            this.overlay = None;
                            this.notify_user(error.to_string(), true, cx);
                            true
                        }
                    }
                });
                if !matches!(finished, Ok(false)) {
                    return;
                }
                cx.background_executor().timer(UNLOCK_POLL_INTERVAL).await;
            }
        }));
        cx.notify();
    }

    pub fn set_lighting(&mut self, change: impl FnOnce(&mut Lighting), cx: &mut Context<Self>) {
        if let Some(editor) = self.editor.as_mut() {
            editor.edit_without_history(|draft| change(&mut draft.lighting));
            self.preview_lighting(cx);
            cx.notify();
        }
    }

    pub fn preview_lighting(&mut self, cx: &mut Context<Self>) {
        let Some(wanted) = self.editor.as_ref().map(|editor| editor.draft().lighting) else {
            return;
        };
        if self.lighting_in_flight || self.busy || !matches!(self.link, Link::Ready) {
            return;
        }
        self.lighting_in_flight = true;
        let session = self.session.clone();
        cx.spawn(async move |this, cx| {
            let actual = cx
                .background_executor()
                .spawn(async move {
                    with_session(&session, |session| session.preview_lighting(&wanted))
                })
                .await;
            this.update(cx, |this, cx| {
                this.lighting_in_flight = false;
                let Some(editor) = this.editor.as_mut() else {
                    return;
                };
                if editor.draft().lighting != wanted {
                    this.preview_lighting(cx);
                } else if let Ok(actual) = actual {
                    if actual.brightness < wanted.brightness {
                        this.light_limit = actual.brightness.max(1);
                    }
                    editor.edit_without_history(|draft| draft.lighting = actual);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn travel(&mut self, step: impl FnOnce(&mut Editor), cx: &mut Context<Self>) {
        if self.overlay.is_some() || self.busy {
            return;
        }
        if let Some(editor) = self.editor.as_mut() {
            let lighting = editor.draft().lighting;
            step(editor);
            let lighting_changed = editor.draft().lighting != lighting;
            if let Some(Slot::Macro { .. }) = self.slot {
                self.slot = None;
            }
            if lighting_changed {
                self.preview_lighting(cx);
            }
            self.keep_labels(cx);
            self.layer = self.layer.min(self.visible_layers().saturating_sub(1));
            cx.notify();
        }
    }

    pub fn discard(&mut self, cx: &mut Context<Self>) {
        self.travel(Editor::discard, cx);
    }

    pub fn after_loading(&mut self, cx: &mut Context<Self>) {
        self.slot = None;
        self.keep_labels(cx);
        self.layer = self.layer.min(self.visible_layers().saturating_sub(1));
        self.preview_lighting(cx);
    }

    pub fn save_sheet(&mut self, extension: &str, cx: &mut Context<Self>) {
        self.overlay = None;
        cx.notify();
        let Some(sheet) = self.sheet() else {
            return;
        };
        let directory = std::env::home_dir().unwrap_or_else(|| PathBuf::from("/"));
        let path = cx.prompt_for_new_path(&directory, Some(&format!("layout.{extension}")));
        let extension = extension.to_owned();
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(mut path))) = path.await else {
                return;
            };
            if path.extension().is_none() {
                path.set_extension(extension);
            }
            let written = cx
                .background_executor()
                .spawn(async move { sheet.write(&path) })
                .await;
            this.update(cx, |this, cx| match written {
                Ok(()) => this.notify_user("Layout saved.", false, cx),
                Err(error) => {
                    this.notify_user(format!("Could not save the layout: {error}"), true, cx)
                }
            })
            .ok();
        })
        .detach();
    }

    pub fn sheet(&self) -> Option<Sheet> {
        let (info, editor) = (self.info.as_ref()?, self.editor.as_ref()?);
        let layers = (0..self.visible_layers()).map(|layer| {
            let name = self.layer_title(layer);
            let number = t(format!("Layer {layer}"));
            let title = if name == number {
                name.to_string()
            } else {
                format!("{number} · {name}")
            };
            let color = tint_color(editor.draft().label(layer).tint).map(gpui::Rgba::from);
            SheetLayer {
                title,
                tint: color.map(|color| (color.r, color.g, color.b)),
                keys: Sheet::keys(&info.definition, |control| {
                    let code = editor
                        .code_at(Slot::Control { layer, control })
                        .unwrap_or_default();
                    let turn = match control {
                        Control::Encoder { clockwise, .. } => {
                            Some(if clockwise { "↻" } else { "↺" }.to_owned())
                        }
                        Control::Key { .. } => code.hold_label(),
                    };
                    let tap = if code.is_none() {
                        String::new()
                    } else {
                        code.tap_label()
                    };
                    (tap, turn)
                }),
            }
        });
        Some(Sheet {
            keyboard: format!("{} · MonoKeys", info.definition.name),
            size: (info.definition.width, info.definition.height),
            layers: layers.collect(),
        })
    }

    pub fn import(&mut self, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(t("Import")),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = paths.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let loaded = backup::read(&path);
            this.update(cx, |this, cx| match (loaded, this.editor.as_mut()) {
                (Ok(snapshot), Some(editor)) => {
                    if editor.load(snapshot) {
                        this.after_loading(cx);
                        this.notify_user("Backup loaded. Review it, then apply.", false, cx);
                    } else {
                        this.notify_user(SessionError::IncompatibleLayout.to_string(), true, cx);
                    }
                }
                (Err(error), _) => this.notify_user(error.to_string(), true, cx),
                (Ok(_), None) => {}
            })
            .ok();
        })
        .detach();
    }

    pub fn export(&mut self, cx: &mut Context<Self>) {
        let Some(snapshot) = self.editor.as_ref().map(|editor| editor.draft().clone()) else {
            return;
        };
        let directory = std::env::home_dir().unwrap_or_else(|| PathBuf::from("/"));
        let path = cx.prompt_for_new_path(&directory, Some("sofle.monokeys.json"));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = path.await else {
                return;
            };
            let written = backup::write(&path, &snapshot);
            this.update(cx, |this, cx| match written {
                Ok(()) => this.notify_user("Backup exported.", false, cx),
                Err(error) => this.notify_user(error.to_string(), true, cx),
            })
            .ok();
        })
        .detach();
    }

    fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(
            self.overlay,
            Some(Overlay::Unlock { started: true, .. } | Overlay::Tester)
        ) {
            return;
        }
        if matches!(self.overlay, Some(Overlay::Install)) {
            self.close_installer(cx);
            return;
        }
        if self.overlay.take().is_none() {
            let in_library = self.page == Page::Screens
                && self
                    .screens
                    .update(cx, |screens, cx| screens.step_out_of_library(cx));
            if in_library {
                return;
            }
            self.placing = None;
            self.slot = None;
            self.search.clear();
            window.focus(&self.root_focus, cx);
        }
        cx.notify();
    }

    fn follow_overlay(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let shown = self.overlay.as_ref().map(discriminant);
        if shown == self.shown_overlay {
            return;
        }
        if self.shown_overlay.is_none() {
            self.focus_before_overlay = window.focused(cx);
        }
        self.shown_overlay = shown;
        let target = match &self.overlay {
            Some(Overlay::RenameAnimation(_)) => self.rename_focus.clone(),
            Some(Overlay::Layer(_)) => self.layer_focus.clone(),
            Some(_) => self.overlay_focus.clone(),
            None => self
                .focus_before_overlay
                .take()
                .unwrap_or_else(|| self.root_focus.clone()),
        };
        window.focus(&target, cx);
    }

    fn move_focus(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_testing() {
            return;
        }
        let start = window.focused(cx);
        let trapped = self.overlay.is_some();
        for _ in 0..MOST_STOPS {
            if forward {
                window.focus_next(cx);
            } else {
                window.focus_prev(cx);
            }
            if !trapped || self.overlay_focus.contains_focused(window, cx) {
                reveal_focus(window, cx);
                cx.notify();
                return;
            }
            if window.focused(cx) == start {
                break;
            }
        }
        window.focus(&self.overlay_focus, cx);
    }

    pub fn confirm_overlay(&mut self, cx: &mut Context<Self>) {
        match self.overlay {
            Some(Overlay::Confirm) => self.apply(cx),
            Some(Overlay::ConfirmScreens(_)) => self.send_screens(cx),
            _ => {}
        }
    }

    pub fn edit_text(
        text: &mut String,
        focus: &FocusHandle,
        event: &KeyDownEvent,
        cx: &mut gpui::App,
        ascii_only: bool,
    ) -> bool {
        crate::text_input::edit_text(text, focus, event, cx, ascii_only)
    }

    fn sidebar(&self, cx: &Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let position = Page::ALL
            .iter()
            .position(|page| *page == self.page)
            .unwrap_or(0);
        let (dot, status): (_, SharedString) = match (&self.link, &self.info) {
            (Link::Ready, Some(info)) => (theme.success, info.definition.name.clone().into()),
            (Link::Failed(error), _) => (theme.danger, t(error.clone())),
            _ => (theme.changed, t("Looking for a keyboard…")),
        };
        let items = Page::ALL.iter().map(|page| {
            let page = *page;
            let active = page == self.page;
            div()
                .id(page.title())
                .h(px(NAV_ITEM_HEIGHT))
                .px_3()
                .flex()
                .items_center()
                .gap_3()
                .rounded(px(10.))
                .text_size(px(13.5))
                .text_color(theme.text)
                .font_weight(if active {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .cursor_pointer()
                .when(!active, |item| item.hover(|style| style.bg(theme.control)))
                .reachable(&theme)
                .on_click(cx.listener(move |this, _, _, cx| this.go_to(page, cx)))
                .child(icon(
                    page.icon(),
                    18.,
                    if active { theme.accent } else { theme.muted },
                ))
                .child(t(page.title()))
        });
        div()
            .flex_none()
            .w(px(SIDEBAR_WIDTH))
            .h_full()
            .pt(px(58.))
            .pb_4()
            .px_3()
            .flex()
            .flex_col()
            .justify_between()
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .absolute()
                            .w_full()
                            .h(px(NAV_ITEM_HEIGHT))
                            .rounded(px(10.))
                            .bg(theme.control_hover)
                            .with_spring(
                                "nav-highlight",
                                SpringAnimation::new(crate::theme::SPRING)
                                    .to(px(position as f32 * NAV_ITEM_HEIGHT)),
                                |pill, top: Pixels| pill.top(top),
                            ),
                    )
                    .children(items),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child({
                        let screens = self.screens.read(cx);
                        div()
                            .id("sidebar-oled-sim")
                            .p_2()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap_2()
                            .rounded(px(14.))
                            .bg(theme.control)
                            .cursor_pointer()
                            .hover(|style| style.bg(theme.control_hover))
                            .on_click(cx.listener(|this, _, _, cx| this.go_to(Page::Screens, cx)))
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.muted)
                                    .child(t("OLED Live Preview")),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .gap_3()
                                    .child(
                                        screens.mini_oled(
                                            monokeys_core::domain::screen::Side::Left,
                                            1.35,
                                        ),
                                    )
                                    .child(screens.mini_oled(
                                        monokeys_core::domain::screen::Side::Right,
                                        1.35,
                                    )),
                            )
                    })
                    .child(
                        div()
                            .p_3()
                            .flex()
                            .items_center()
                            .gap_3()
                            .rounded(px(14.))
                            .bg(theme.control)
                            .child(icon(Icon::Keyboard, 22., theme.text))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .when(matches!(self.link, Link::Failed(_)), |status| {
                                                status.text_size(px(11.5)).line_height(px(15.))
                                            })
                                            .line_clamp(3)
                                            .child(status),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.))
                                            .text_color(theme.muted)
                                            .child(concat!("MonoKeys ", env!("CARGO_PKG_VERSION"))),
                                    ),
                            )
                            .child(div().flex_none().size(px(8.)).rounded_full().bg(dot)),
                    ),
            )
    }

    fn empty_state(&self) -> AnyElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_2()
            .child(icon(Icon::Keyboard, 64., self.theme.muted))
            .child(
                div()
                    .text_size(px(20.))
                    .font_weight(FontWeight::BOLD)
                    .child(t("Connect your keyboard")),
            )
            .child(
                div()
                    .text_color(self.theme.muted)
                    .child(t("MonoKeys works with any keyboard running Vial firmware.")),
            )
            .into_any_element()
    }

    fn content(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if self.page == Page::Screens {
            let theme = self.theme;
            let layers = self.visible_layers();
            self.screens.update(cx, |screens, _| {
                screens.theme = theme;
                screens.layers = usize::from(layers.max(FIRST_LAYERS));
            });
            return self.screens.clone().into_any_element();
        }
        if self.editor.is_none() {
            return self.empty_state();
        }
        match self.page {
            Page::Keys => self.keys_page(window, cx),
            Page::Macros => self.macros_page(window, cx),
            Page::Combos => self.combos_page(window, cx),
            Page::TapDance => self.tap_dance_page(window, cx),
            Page::Lighting => self.lighting_page(cx),
            Page::Settings => self.settings_page(cx),
            Page::Screens => self.screens.clone().into_any_element(),
        }
    }
}

impl Render for MonoKeys {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let content = self.content(window, cx);
        self.follow_overlay(window, cx);
        let overlay = self.overlay_layer(window, cx);
        let pending = self.pending_bar(cx);
        let toast = self.toast_layer();
        div()
            .size_full()
            .relative()
            .font_family(".SystemUIFont")
            .text_size(px(13.))
            .text_color(theme.text)
            .track_focus(&self.root_focus)
            .on_action(
                cx.listener(|this, _: &FocusNext, window, cx| this.move_focus(true, window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &FocusPrevious, window, cx| {
                    this.move_focus(false, window, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &ApplyChanges, _, cx| this.request_apply(cx)))
            .on_action(cx.listener(|this, _: &Undo, _, cx| {
                this.travel(
                    |editor| {
                        editor.undo();
                    },
                    cx,
                )
            }))
            .on_action(cx.listener(|this, _: &Redo, _, cx| {
                this.travel(
                    |editor| {
                        editor.redo();
                    },
                    cx,
                )
            }))
            .on_action(cx.listener(|this, _: &ImportBackup, _, cx| {
                if this.overlay.is_none() {
                    this.import(cx)
                }
            }))
            .on_action(cx.listener(|this, _: &ExportBackup, _, cx| {
                if this.overlay.is_none() {
                    this.export(cx)
                }
            }))
            .on_action(cx.listener(|this, _: &DismissOverlay, window, cx| this.dismiss(window, cx)))
            .when_some(self.backdrop.clone(), |root, backdrop| {
                root.child(div().absolute().inset_0().child(backdrop))
            })
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .occlude()
                    .flex()
                    .child(self.sidebar(cx))
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .my_2()
                            .mr_2()
                            .rounded(px(20.))
                            .border_1()
                            .border_color(theme.border)
                            .bg(theme.content)
                            .overflow_hidden()
                            .child(content),
                    )
                    .child(
                        div()
                            .id("titlebar")
                            .absolute()
                            .top_0()
                            .left_0()
                            .w(px(SIDEBAR_WIDTH))
                            .h(px(48.))
                            .on_mouse_down(MouseButton::Left, |event, window, _| {
                                if event.click_count == 2 {
                                    window.titlebar_double_click();
                                } else {
                                    window.start_window_move();
                                }
                            }),
                    )
                    .children(pending)
                    .children(toast)
                    .children(overlay),
            )
    }
}
