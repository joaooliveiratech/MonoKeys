use gpui::{
    AnyWindowHandle, Entity, HeadlessAppContext, KeyUpEvent, Keystroke, Modifiers, MouseButton,
    MouseDownEvent, MouseUpEvent, PlatformInput, WindowHandle, point, prelude::*, px, size,
};
use monokeys::{
    animations::ANIMATIONS,
    app::{MonoKeys, Overlay, Page, Platform},
    i18n,
    icons::Assets,
    installer::{FIRMWARE, Step},
    mac_apps::Apps,
    navigation,
    saved::{ProfileQuestion, SavedKind},
    screens::{Screens, Tool},
    theme::Theme,
};
use monokeys_core::{
    adapters::{
        backup::FileBackupStore,
        library::{BuiltIn, FolderLibrary},
        media::FileDecoder,
        preferences::{Language, PreferenceStore},
        profiles::ProfileStore,
        screen_store::FileScreenStore,
        simulator::Simulator,
        vial::VialKeyboard,
    },
    domain::{
        caption::HostStatus,
        caption::{Item, Motion, Place},
        keycode::{Category, Keycode},
        layout::Control,
        lighting::Family,
        macros::MacroAction,
        port::{BootDrives, BootError, GifSearch, LibraryShelf, WebError},
        recipes,
        screen::{Arrangement, Room, Side},
        snapshot::{AppName, Tint},
    },
    usecase::{editor::Slot, session::Session, studio::Studio},
};
use std::{
    path::{Path, PathBuf},
    process::Command,
    rc::Rc,
    sync::{Arc, Mutex},
    time::Duration,
};

#[derive(Default)]
struct FakeDrives {
    drive: Mutex<Option<PathBuf>>,
    copies: Mutex<Vec<usize>>,
    refuses: Mutex<bool>,
}

impl BootDrives for FakeDrives {
    fn find(&self) -> Result<Option<PathBuf>, BootError> {
        Ok(self.drive.lock().unwrap().clone())
    }

    fn install(&self, _: &Path, firmware: &[u8]) -> Result<(), BootError> {
        if *self.refuses.lock().unwrap() {
            return Err(BootError::StillWaiting);
        }
        assert!(firmware == FIRMWARE);
        *self.drive.lock().unwrap() = None;
        self.copies.lock().unwrap().push(firmware.len());
        Ok(())
    }
}

#[derive(Clone, Default)]
struct FakeWeb {
    asked: Arc<Mutex<Vec<(String, usize)>>>,
    offline: Arc<Mutex<bool>>,
}

impl GifSearch for FakeWeb {
    fn search(&self, theme: &str, page: usize) -> Result<Vec<String>, WebError> {
        self.asked.lock().unwrap().push((theme.into(), page));
        if *self.offline.lock().unwrap() {
            return Err(WebError::Unreachable);
        }
        let shown = ANIMATIONS.iter().map(|(name, _)| (*name).to_owned());
        Ok(shown.skip(17 + page * 17).take(17).collect())
    }

    fn fetch(&self, ids: &[String], folder: &Path) -> Vec<PathBuf> {
        let content = |id: &String| ANIMATIONS.iter().find(|(name, _)| name == id).unwrap().1;
        let write = |id: &String| {
            let path = folder.join(id);
            std::fs::write(&path, content(id)).unwrap();
            path
        };
        ids.iter().map(write).collect()
    }
}

struct Harness {
    cx: HeadlessAppContext,
    window: WindowHandle<MonoKeys>,
    view: Entity<MonoKeys>,
    keyboard: Simulator,
    drives: Arc<FakeDrives>,
    front: Arc<Mutex<Option<AppName>>>,
    web: FakeWeb,
    backups: tempfile::TempDir,
}

const Q_KEY: Slot = Slot::Control {
    layer: 0,
    control: Control::Key { row: 1, col: 1 },
};

fn app_named(name: &str) -> AppName {
    AppName {
        id: format!("test.{}", name.to_lowercase()),
        name: name.into(),
    }
}

impl Harness {
    fn new(connected: bool) -> Self {
        Self::with_animations(connected, &[])
    }

    fn with_layers(layers: usize) -> Self {
        Self::start(Simulator::with_layers(layers), &[])
    }

    fn with_animations(connected: bool, built_in: &'static [BuiltIn]) -> Self {
        let keyboard = Simulator::default();
        keyboard.firmware().connected = connected;
        Self::start(keyboard, built_in)
    }

    fn start(keyboard: Simulator, built_in: &'static [BuiltIn]) -> Self {
        let backups = tempfile::tempdir().unwrap();
        let connector = {
            let (keyboard, directory) = (keyboard.clone(), backups.path().to_path_buf());
            Arc::new(move || {
                Session::open(
                    Box::new(VialKeyboard::new(keyboard.clone())),
                    Box::new(FileBackupStore::new(directory.clone())),
                )
            })
        };
        let store = FileScreenStore::new(backups.path().join("screens"));
        let web = FakeWeb::default();
        let library = FolderLibrary::new(backups.path().join("library"), built_in)
            .discarding_with(|path| std::fs::remove_file(path));
        let studio = Studio::new(
            Box::new(FileDecoder),
            Box::new(store),
            Box::new(library),
            Box::new(web.clone()),
        );
        let drives = Arc::new(FakeDrives::default());
        let front = Arc::new(Mutex::new(None));
        let platform = Platform {
            drives: drives.clone(),
            host: Arc::new(|| HostStatus {
                battery: Some(87),
                clock: "14:32".into(),
                ..HostStatus::default()
            }),
            preferences: PreferenceStore::new(backups.path().join("preferences/file.json")),
            backups: backups.path().to_path_buf(),
            profiles: ProfileStore::new(backups.path().join("profiles"))
                .discarding_with(|path| std::fs::remove_file(path)),
            apps: Apps {
                front: Rc::new({
                    let front = front.clone();
                    move || front.lock().unwrap().clone()
                }),
                running: Rc::new(|| vec![app_named("Code"), app_named("Notes")]),
            },
        };
        let text_system = gpui_platform::current_platform(true).text_system();
        let mut cx = HeadlessAppContext::with_platform(text_system, Arc::new(Assets), || {
            gpui_platform::current_headless_renderer()
        });
        cx.update(monokeys::bind_keys);
        let window = cx
            .open_window(size(px(1240.), px(820.)), |window, cx| {
                cx.new(|cx| MonoKeys::new(connector, Arc::new(studio), platform, window, cx))
            })
            .unwrap();
        let view = cx.update(|cx| window.entity(cx)).unwrap();
        let mut harness = Self {
            cx,
            window,
            view,
            keyboard,
            drives,
            front,
            web,
            backups,
        };
        harness.settle();
        harness
    }

    fn settle(&mut self) {
        for _ in 0..40 {
            self.cx.run_until_parked();
            self.cx.advance_clock(Duration::from_millis(30));
            self.draw();
        }
    }

    fn draw(&mut self) {
        let window: AnyWindowHandle = self.window.into();
        self.cx
            .update_window(window, |_, window, cx| {
                window.simulate_next_frame(cx);
                window.draw(cx).clear(cx);
            })
            .unwrap();
    }

    fn act(&mut self, action: impl FnOnce(&mut MonoKeys, &mut gpui::Context<MonoKeys>)) {
        let view = self.view.clone();
        self.cx.update(|cx| view.update(cx, action));
        self.settle();
    }

    fn state<R>(&mut self, read: impl FnOnce(&MonoKeys) -> R) -> R {
        let view = self.view.clone();
        self.cx.update(|cx| read(view.read(cx)))
    }

    fn click(&mut self, x: f32, y: f32) {
        let position = point(px(x), px(y));
        let window: AnyWindowHandle = self.window.into();
        self.cx
            .update_window(window, |_, window, cx| {
                window.simulate_mouse_move(position, cx);
                window.dispatch_event(
                    PlatformInput::MouseDown(MouseDownEvent {
                        button: MouseButton::Left,
                        position,
                        modifiers: Modifiers::default(),
                        click_count: 1,
                        first_mouse: false,
                    }),
                    cx,
                );
                window.dispatch_event(
                    PlatformInput::MouseUp(MouseUpEvent {
                        button: MouseButton::Left,
                        position,
                        modifiers: Modifiers::default(),
                        click_count: 1,
                    }),
                    cx,
                );
            })
            .unwrap();
        self.settle();
    }

    fn focused(&mut self) -> gpui::Bounds<gpui::Pixels> {
        let window: AnyWindowHandle = self.window.into();
        self.cx
            .update_window(window, |_, window, cx| navigation::reveal_focus(window, cx))
            .unwrap();
        self.cx.run_until_parked();
        navigation::focused_bounds().expect("nothing is focused")
    }

    fn press(&mut self, keys: &'static str) {
        let window: AnyWindowHandle = self.window.into();
        for key in keys.split(' ') {
            let keystroke = Keystroke::parse(key).unwrap().with_simulated_ime();
            self.cx
                .update_window(window, |_, window, cx| {
                    window.dispatch_keystroke(keystroke.clone(), cx);
                    window.dispatch_event(PlatformInput::KeyUp(KeyUpEvent { keystroke }), cx);
                    window.draw(cx).clear(cx);
                })
                .unwrap();
        }
        self.settle();
    }

    fn screenshot(&mut self, name: &str) {
        for (suffix, theme) in [("", Theme::light()), ("-dark", Theme::dark())] {
            let view = self.view.clone();
            self.cx.update(|cx| {
                view.update(cx, |app, cx| {
                    app.theme = theme;
                    cx.notify();
                })
            });
            self.capture(&format!("{name}{suffix}"));
        }
    }

    fn capture(&mut self, name: &str) {
        self.draw();
        let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/screenshots");
        std::fs::create_dir_all(&directory).unwrap();
        let image = self.cx.capture_screenshot(self.window.into()).unwrap();
        image.save(directory.join(format!("{name}.png"))).unwrap();
    }
}

fn remaps_a_key_and_saves_it_after_confirmation() {
    let mut app = Harness::new(true);
    app.screenshot("keys");
    app.act(|app, cx| app.select(Q_KEY, cx));
    app.act(|app, cx| app.assign(Keycode(0x5221), cx));
    app.screenshot("keys-changed");
    assert_eq!(app.keyboard.firmware().keymap[7], 0x14);

    app.act(|app, cx| app.request_apply(cx));
    assert!(app.state(|app| matches!(app.overlay, Some(Overlay::Confirm))));
    assert_eq!(app.keyboard.firmware().keymap[7], 0x14);
    app.screenshot("confirm");

    app.act(|app, cx| app.apply(cx));
    assert_eq!(app.keyboard.firmware().keymap[7], 0x5221);
    assert!(app.state(|app| app.editor.as_ref().unwrap().changes().is_empty()));
    app.screenshot("saved");
}

fn macros_wait_for_the_unlock_keys() {
    let mut app = Harness::new(true);
    app.act(|app, cx| app.go_to(Page::Macros, cx));
    app.act(|app, cx| {
        app.editor.as_mut().unwrap().edit(|draft| {
            draft.macros[0] = vec![
                MacroAction::Down(Keycode(0xE3)),
                MacroAction::Tap(Keycode(0x06)),
                MacroAction::Up(Keycode(0xE3)),
                MacroAction::Delay(150),
                MacroAction::Text("hi".into()),
            ]
        });
        app.select(Slot::Macro { index: 0, step: 1 }, cx);
    });
    app.screenshot("macros");
    app.act(|app, cx| app.apply(cx));
    app.screenshot("unlock");
    assert!(app.state(|app| matches!(app.overlay, Some(Overlay::Unlock { started: false, .. }))));
    assert!(!app.keyboard.firmware().unlocking);

    app.act(|app, cx| app.start_unlock(cx));
    assert_eq!(app.keyboard.firmware().macros[0], 0);
    app.keyboard.firmware().holding_unlock_keys = true;
    for _ in 0..8 {
        app.settle();
    }
    let firmware = app.keyboard.firmware();
    assert_eq!(firmware.macros[..3], [1, 2, 0xE3]);
    assert!(!firmware.unlocked);
}

fn examples_fill_free_slots_and_reach_a_key() {
    let mut app = Harness::new(true);
    app.act(|app, cx| app.go_to(Page::Macros, cx));
    app.screenshot("macros-empty");
    let email = recipes::macros().remove(0).content;
    app.act(|app, cx| app.add_macro(email.clone(), cx));
    app.act(|app, cx| app.add_macro(recipes::macros().remove(5).content, cx));
    app.screenshot("macros-example");
    let draft = |app: &mut Harness| app.state(|app| app.editor.as_ref().unwrap().draft().clone());
    assert_eq!(draft(&mut app).macros[0], email);
    assert_eq!(draft(&mut app).macros[1].len(), 6);
    assert_eq!(app.state(|app| app.entry), 1);

    app.act(|app, cx| app.move_step(1, 0, false, cx));
    assert_eq!(
        draft(&mut app).macros[1],
        recipes::macros().remove(5).content
    );
    app.act(|app, cx| app.move_step(1, 0, true, cx));
    let first = recipes::macros().remove(5).content[0].clone();
    assert_eq!(draft(&mut app).macros[1][1], first);

    app.act(|app, cx| app.start_placing(Keycode::macro_slot(1), cx));
    assert!(app.state(|app| app.page == Page::Keys));
    app.screenshot("keys-placing");
    app.act(|app, cx| app.press_key(Q_KEY, cx));
    assert_eq!(draft(&mut app).layers[0][7], Keycode::macro_slot(1));
    assert!(app.state(|app| app.placing.is_none() && app.slot == Some(Q_KEY)));
    app.act(|app, cx| app.press_key(Q_KEY, cx));
    assert_eq!(draft(&mut app).layers[0][7], Keycode::macro_slot(1));

    app.act(|app, cx| app.go_to(Page::Combos, cx));
    app.act(|app, cx| app.add_combo(recipes::combos().remove(0).content, cx));
    app.screenshot("combos-example");
    app.act(|app, cx| app.select(Slot::Combo { index: 0, field: 1 }, cx));
    app.screenshot("combos-editing");
    app.act(|app, cx| app.go_to(Page::TapDance, cx));
    app.act(|app, cx| app.add_tap_dance(recipes::tap_dances().remove(3).content, cx));
    app.screenshot("tap-dance-example");
    app.act(|app, cx| app.select(Slot::TapDance { index: 0, field: 0 }, cx));
    app.screenshot("tap-dance-editing");
    assert_eq!(
        draft(&mut app).combos[0],
        recipes::combos().remove(0).content
    );
    for _ in 0..40 {
        app.act(|app, cx| app.add_combo(recipes::combos().remove(1).content, cx));
    }
    let combos = draft(&mut app).combos;
    assert_eq!(combos[0], recipes::combos().remove(0).content);
    assert_eq!(combos[31], recipes::combos().remove(1).content);
    assert!(app.state(|app| app.toast.as_ref().is_some_and(|toast| toast.failed)));
}

fn the_picker_leaves_out_what_has_its_own_page() {
    let mut app = Harness::new(true);
    app.act(|app, cx| app.select(Q_KEY, cx));
    for category in Category::WITHOUT_OWN_PAGE {
        app.act(|app, cx| {
            app.category = category;
            cx.notify();
        });
        app.capture(&format!("picker-{}", category.title().to_lowercase()));
    }
    for owned in [Category::Lighting, Category::Macros, Category::TapDance] {
        assert!(!Category::WITHOUT_OWN_PAGE.contains(&owned));
    }
    app.act(|app, cx| {
        app.search = "volume".into();
        cx.notify();
    });
    app.capture("picker-search");
    app.act(|app, cx| {
        app.search = "zzz".into();
        cx.notify();
    });
    app.capture("picker-nothing");
}

fn looks_are_saved_and_removed_after_confirmation() {
    let mut app = Harness::new(true);
    app.act(|app, cx| app.go_to(Page::Lighting, cx));
    app.act(|app, cx| {
        app.set_lighting(
            |light| (light.effect, light.hue, light.saturation) = (1, 77, 200),
            cx,
        )
    });
    app.act(|app, cx| app.save_look(cx));
    app.act(|app, cx| app.save_look(cx));
    app.screenshot("lighting-saved-look");
    assert_eq!(app.state(|app| app.looks.len()), 1);
    let stored = PreferenceStore::new(app.backups.path().join("preferences/file.json"));
    assert_eq!(stored.load().looks[0].hue, 77);
    app.act(|app, cx| app.set_language(Language::Spanish, cx));
    assert_eq!(stored.load().looks.len(), 1);
    app.act(|app, cx| {
        app.overlay = Some(Overlay::RemoveLook(0));
        cx.notify();
    });
    app.capture("es-remove-look");
    assert_eq!(app.state(|app| app.looks.len()), 1);
    app.act(|app, cx| app.remove_look(cx));
    assert!(stored.load().looks.is_empty());
}

fn settings_show_the_state_of_the_keyboard() {
    let mut app = Harness::new(true);
    app.keyboard.firmware().screens = Some(Default::default());
    app.keyboard.firmware().screens_version = 2;
    app.act(|app, cx| app.go_to(Page::Settings, cx));
    app.screenshot("settings-health");
    let versions = |app: &mut Harness| {
        app.state(|app| {
            let health = app.health.as_ref().unwrap();
            (
                health
                    .screens
                    .map(|screen| screen.map(|screen| screen.version)),
                health.backups,
            )
        })
    };
    assert_eq!(versions(&mut app), ([Some(2), Some(2)], 0));
    app.keyboard.firmware().halves_joined = false;
    app.act(|app, cx| app.back_up(cx));
    assert_eq!(versions(&mut app), ([Some(2), None], 1));
}

fn typing_edits_macro_text() {
    let mut app = Harness::new(true);
    app.act(|app, cx| app.go_to(Page::Macros, cx));
    app.act(|app, cx| {
        app.editor
            .as_mut()
            .unwrap()
            .edit(|draft| draft.macros[0].push(MacroAction::Text(String::new())));
        app.select(Slot::Macro { index: 0, step: 0 }, cx);
    });
    let focus = app.state(|app| app.text_focus.clone());
    let window: AnyWindowHandle = app.window.into();
    app.cx
        .update_window(window, |_, window, cx| window.focus(&focus, cx))
        .unwrap();
    app.settle();
    app.press("h i x backspace enter");
    let text = |app: &mut Harness| {
        app.state(|app| app.editor.as_ref().unwrap().draft().macros[0][0].clone())
    };
    assert_eq!(text(&mut app), MacroAction::Text("hi\n".into()));
    app.press("a left left enter left left b end c");
    assert_eq!(text(&mut app), MacroAction::Text("hbi\n\nac".into()));
    app.press("ã é");
    assert_eq!(text(&mut app), MacroAction::Text("hbi\n\nacae".into()));
    app.press("shift-home x");
    assert_eq!(text(&mut app), MacroAction::Text("x".into()));
}

fn tab_walks_the_window_and_enter_activates() {
    let mut app = Harness::new(true);
    app.press("tab tab");
    app.capture("focus-sidebar");
    app.press("enter");
    assert!(app.state(|app| app.page == Page::Macros));
    app.press("shift-tab space");
    assert!(app.state(|app| app.page == Page::Keys));

    app.act(|app, cx| app.go_to(Page::Settings, cx));
    let mut seen = Vec::new();
    for _ in 0..60 {
        app.press("tab");
        let bounds = app.focused();
        assert!(
            bounds.top() >= px(0.) && bounds.top() < px(820.),
            "{bounds:?}"
        );
        seen.push(bounds);
    }
    assert!(seen.iter().any(|bounds| bounds.left() > px(700.)));
}

fn arrows_choose_a_key_and_search_assigns_it() {
    let mut app = Harness::new(true);
    app.act(|app, cx| app.select(Q_KEY, cx));
    let selected = |app: &mut Harness| app.state(|app| app.slot);
    for _ in 0..40 {
        app.press("right");
        if selected(&mut app) != Some(Q_KEY) {
            break;
        }
        app.press("tab");
    }
    let moved = selected(&mut app).unwrap();
    assert!(matches!(
        moved,
        Slot::Control {
            control: Control::Key { row: 1, col: 2 },
            ..
        }
    ));
    app.capture("focus-keyboard");
    app.press("enter v o l u m e enter");
    let code = app.state(|app| app.editor.as_ref().unwrap().code_at(moved).unwrap());
    assert!(code.matches("volume"), "{code:?}");
}

fn tab_stays_inside_an_open_dialog() {
    let mut app = Harness::new(true);
    app.act(|app, cx| app.select(Q_KEY, cx));
    app.act(|app, cx| app.assign(Keycode(0x04), cx));
    app.press("cmd-s");
    assert!(app.state(|app| matches!(app.overlay, Some(Overlay::Confirm))));
    for _ in 0..5 {
        app.press("tab");
        let bounds = app.focused();
        assert!(
            bounds.left() > px(400.) && bounds.right() < px(840.),
            "{bounds:?}"
        );
    }
    app.capture("focus-dialog");
    app.press("escape");
    assert!(app.state(|app| app.overlay.is_none()));
    app.press("cmd-s enter");
    assert!(app.state(|app| app.overlay.is_none()));
    assert_eq!(
        app.state(|app| app.editor.as_ref().unwrap().changes().len()),
        0
    );
}

fn sliders_answer_to_the_arrows() {
    let mut app = Harness::new(true);
    app.act(|app, cx| app.go_to(Page::Lighting, cx));
    app.act(|app, cx| app.set_lighting(|light| light.effect = 1, cx));
    let hue =
        |app: &mut Harness| app.state(|app| app.editor.as_ref().unwrap().draft().lighting.hue);
    let before = hue(&mut app);
    for _ in 0..80 {
        app.press("tab right");
        if hue(&mut app) != before {
            break;
        }
    }
    assert_eq!(hue(&mut app), before + 5);
    app.press("shift-left");
    assert_eq!(hue(&mut app), before + 5 - 50);
    app.press("home");
    assert_eq!(hue(&mut app), 0);
}

fn the_time_to_turn_off_reaches_both_halves() {
    let mut app = Harness::with_animations(true, ANIMATIONS);
    app.keyboard.firmware().screens = Some(Default::default());
    app.keyboard.firmware().screens_version = 3;
    app.act(|app, cx| app.go_to(Page::Screens, cx));
    let screens = app.state(|app| app.screens.clone());
    app.cx.update(|cx| {
        screens.update(cx, |screens, cx| {
            screens.edit(|project| project.change_sleep(false), cx)
        })
    });
    app.settle();
    app.act(|app, cx| app.request_send_screens(cx));
    assert!(app.state(|app| matches!(app.overlay, Some(Overlay::Install))));
    app.act(|app, cx| app.close_installer(cx));

    app.keyboard.firmware().screens_version = 4;
    app.act(|app, cx| app.request_send_screens(cx));
    app.screenshot("screens-sleep-confirm");
    app.act(|app, cx| app.send_screens(cx));
    for _ in 0..100 {
        if app.state(|app| app.busy) {
            std::thread::sleep(Duration::from_millis(20));
            app.settle();
        }
    }
    let stored = app.keyboard.firmware().screens.clone().unwrap();
    for screen in stored {
        assert_eq!(screen.settings[161..], [120, 0]);
    }
}

fn converts_several_files_and_names_the_broken_one() {
    let mut app = Harness::with_animations(false, &[]);
    app.act(|app, cx| app.go_to(Page::Screens, cx));
    let folder = app.backups.path().to_path_buf();
    let sources = ["one.gif", "broken.gif", "two.gif"].map(|name| folder.join(name));
    write_animation(&sources[0]);
    std::fs::write(&sources[1], "GIF89a, but not really").unwrap();
    write_animation(&sources[2]);
    let screens = app.state(|app| app.screens.clone());
    app.cx.update(|cx| {
        screens.update(cx, |screens, cx| {
            screens.browse(cx);
            screens.convert_to_library(sources.to_vec(), cx);
        })
    });
    app.settle();
    let names: Vec<_> = app.cx.update(|cx| {
        let screens = screens.read(cx);
        assert!(screens.converting.is_none());
        let gallery = screens.gallery.as_ref().unwrap();
        assert!(gallery.problem.as_ref().unwrap().contains("broken.gif"));
        gallery
            .tiles
            .iter()
            .map(|tile| tile.item.name.clone())
            .collect()
    });
    assert_eq!(names, ["one", "two"]);
    app.screenshot("library-converted");
    app.press("escape");
    assert!(app.cx.update(|cx| screens.read(cx).gallery.is_none()));
}

fn lighting_previews_live_and_persists_only_on_apply() {
    let mut app = Harness::new(true);
    app.act(|app, cx| app.go_to(Page::Lighting, cx));
    app.act(|app, cx| app.set_lighting(|light| light.hue = 20, cx));
    app.screenshot("lighting");
    assert_eq!(app.keyboard.firmware().lighting[&0x83][0], 20);
    assert_eq!(app.keyboard.firmware().saved_lighting[&0x83][0], 190);

    app.act(|app, cx| app.discard(cx));
    assert_eq!(app.keyboard.firmware().lighting[&0x83][0], 190);

    app.act(|app, cx| app.set_lighting(|light| light.hue = 30, cx));
    app.act(|app, cx| app.apply(cx));
    assert_eq!(app.keyboard.firmware().saved_lighting[&0x83][0], 30);
}

fn choosing_an_effect_keeps_the_variant_of_its_family() {
    let mut app = Harness::new(true);
    app.act(|app, cx| app.go_to(Page::Lighting, cx));
    app.act(|app, cx| app.choose_family(Family::Snake, cx));
    assert_eq!(app.keyboard.firmware().lighting[&0x81][0], 15);
    app.screenshot("lighting-snake");
    app.act(|app, cx| app.choose_family(Family::RainbowSwirl, cx));
    assert_eq!(app.keyboard.firmware().lighting[&0x81][0], 9);
    app.screenshot("lighting-swirl");

    app.act(|app, cx| app.set_lighting(|light| light.effect = 12, cx));
    app.act(|app, cx| app.choose_family(Family::RainbowSwirl, cx));
    assert_eq!(app.keyboard.firmware().lighting[&0x81][0], 12);
}

fn unplugging_keeps_the_pending_edits() {
    let mut app = Harness::new(true);
    app.act(|app, cx| app.select(Q_KEY, cx));
    app.act(|app, cx| app.assign(Keycode(0x04), cx));
    app.keyboard.firmware().connected = false;
    for _ in 0..3 {
        app.settle();
    }
    app.act(|app, cx| app.request_apply(cx));
    assert!(app.state(|app| app.overlay.is_none()));
    app.keyboard.firmware().connected = true;
    for _ in 0..3 {
        app.settle();
    }
    assert_eq!(
        app.state(|app| app.editor.as_ref().unwrap().changes().len()),
        1
    );
    app.act(|app, cx| app.request_apply(cx));
    assert!(app.state(|app| app.overlay.is_some()));
}

fn clicking_the_sidebar_opens_each_page() {
    let mut app = Harness::new(true);
    app.click(80., 58. + 36. * 2.5);
    assert!(app.state(|app| app.page == Page::Combos));
    app.screenshot("combos");
    app.click(80., 58. + 36. * 3.5);
    assert!(app.state(|app| app.page == Page::TapDance));
    app.screenshot("tap-dance");
    app.click(80., 58. + 36. * 6.5);
    assert!(app.state(|app| app.page == Page::Settings));
    app.screenshot("settings");
}

fn write_animation(path: &std::path::Path) {
    let file = std::fs::File::create(path).unwrap();
    let mut encoder = image::codecs::gif::GifEncoder::new(file);
    for step in 0..24u32 {
        let image = image::RgbaImage::from_fn(128, 256, |x, y| {
            let (dx, dy) = (x as f32 - 64., y as f32 - 40. - step as f32 * 7.);
            let distance = (dx * dx + dy * dy).sqrt();
            let ball = (1. - distance / 60.).clamp(0., 1.);
            let tone = (ball * 255.).max(y as f32 / 6.) as u8;
            image::Rgba([tone, tone, tone, 255])
        });
        let delay = image::Delay::from_numer_denom_ms(100, 1);
        encoder
            .encode_frame(image::Frame::from_parts(image, 0, 0, delay))
            .unwrap();
    }
}

fn animations_are_imported_edited_and_kept() {
    let mut app = Harness::new(false);
    app.click(80., 58. + 36. * 5.5);
    assert!(app.state(|app| app.page == Page::Screens));
    app.screenshot("screens-empty");
    let path = app.backups.path().join("ball.gif");
    write_animation(&path);
    let screens = app.state(|app| app.screens.clone());
    app.cx.update(|cx| {
        screens.update(cx, |screens, cx| screens.import(Side::Left, path, cx));
    });
    app.settle();
    let lengths = |app: &mut Harness| {
        let screens = screens.clone();
        app.cx
            .update(|cx| screens.read(cx).frames.each_ref().map(Vec::len))
    };
    assert_eq!(lengths(&mut app), [36, 0]);
    app.screenshot("screens");
    let position = |app: &mut Harness| app.cx.update(|cx| screens.read(cx).position);
    let window: AnyWindowHandle = app.window.into();
    app.cx
        .update_window(window, |_, window, _| window.activate_window())
        .unwrap();
    app.settle();
    assert_ne!(position(&mut app), 0);
    app.cx
        .update(|cx| screens.update(cx, |screens, _| screens.playing = false));
    let paused = position(&mut app);
    app.settle();
    assert_eq!(position(&mut app), paused);

    app.cx.update(|cx| {
        screens.update(cx, |screens, cx| {
            screens.edit(|project| project.arrangement = Arrangement::Span, cx);
            screens.restyle(|look| look.speed = 2., cx);
        });
    });
    app.settle();
    assert_eq!(lengths(&mut app), [18, 18]);
    app.screenshot("screens-span");

    let store = FileScreenStore::new(app.backups.path().join("screens"));
    let library = FolderLibrary::new(app.backups.path().join("library"), &[]);
    let (saved, clips) = Studio::new(
        Box::new(FileDecoder),
        Box::new(store),
        Box::new(library),
        Box::new(FakeWeb::default()),
    )
    .open()
    .unwrap();
    assert_eq!(saved.arrangement, Arrangement::Span);
    assert_eq!(saved.panels[0].look.speed, 2.);
    assert_eq!(clips[0].as_ref().unwrap().pictures.len(), 24);

    app.cx
        .update(|cx| screens.update(cx, |screens, cx| screens.remove(cx)));
    app.settle();
    assert_eq!(lengths(&mut app), [0, 0]);
}

fn picks_animations_from_the_library() {
    let mut app = Harness::with_animations(false, ANIMATIONS);
    write_animation(&app.backups.path().join("library/Mine.gif"));
    app.act(|app, cx| app.go_to(Page::Screens, cx));
    let screens = app.state(|app| app.screens.clone());
    let names = |app: &mut Harness| {
        let screens = screens.clone();
        app.cx.update(|cx| {
            let project = &screens.read(cx).project;
            let media = project.panels.each_ref().map(|panel| panel.media.clone());
            (
                project.arrangement,
                media.map(|media| media.map(|media| media.name)),
            )
        })
    };
    let name = |name: &str| Some(name.to_owned());
    assert_eq!(
        names(&mut app),
        (
            Arrangement::Separate,
            [name("Drum Cat.gif"), name("Space Dogfight.gif")]
        )
    );
    app.screenshot("screens-default");

    let find = |app: &mut Harness, wanted: &str| {
        app.cx
            .update(|cx| screens.update(cx, |screens, cx| screens.browse(cx)));
        app.settle();
        app.cx.update(|cx| {
            let gallery = screens.read(cx).gallery.as_ref().unwrap();
            assert_eq!(gallery.tiles.len(), ANIMATIONS.len() + 1);
            gallery
                .tiles
                .iter()
                .position(|tile| tile.item.name == wanted)
                .unwrap()
        })
    };
    let pick = |app: &mut Harness, index: usize| {
        app.cx
            .update(|cx| screens.update(cx, |screens, cx| screens.pick(index, cx)));
        app.settle();
        assert!(app.cx.update(|cx| screens.read(cx).gallery.is_none()));
    };

    let wide = find(&mut app, "Aquarium (wide)");
    app.screenshot("library");
    app.cx.update(|cx| {
        screens.update(cx, |screens, cx| {
            screens.library_search = "buddy".into();
            screens.shelf = Some(LibraryShelf::BuiltIn);
            cx.notify();
        })
    });
    app.settle();
    app.capture("library-search");
    app.cx
        .update(|cx| screens.update(cx, |screens, cx| screens.hover(1, true, cx)));
    app.settle();
    let previewing = app.cx.update(|cx| screens.read(cx).previewing());
    assert!(matches!(previewing, Some((1, elapsed)) if elapsed > 0));
    app.cx
        .update(|cx| screens.update(cx, |screens, cx| screens.hover(1, false, cx)));
    assert_eq!(app.cx.update(|cx| screens.read(cx).previewing()), None);

    pick(&mut app, wide);
    assert_eq!(
        names(&mut app),
        (
            Arrangement::Separate,
            [name("Aquarium (wide).gif"), name("Space Dogfight.gif")]
        )
    );

    app.cx.update(|cx| {
        screens.update(cx, |screens, cx| {
            screens.side = Side::Right;
            cx.notify();
        })
    });
    let narrow = find(&mut app, "Snake");
    pick(&mut app, narrow);
    let wide = find(&mut app, "Digital Rain (wide)");
    app.screenshot("library-right");
    pick(&mut app, wide);
    assert_eq!(
        names(&mut app),
        (
            Arrangement::Separate,
            [name("Aquarium (wide).gif"), name("Digital Rain (wide).gif")]
        )
    );
    app.screenshot("screens-individual");

    app.cx
        .update(|cx| screens.update(cx, |screens, cx| screens.arrange(Arrangement::Span, cx)));
    let wide = find(&mut app, "Aquarium (wide)");
    pick(&mut app, wide);
    assert_eq!(names(&mut app).0, Arrangement::Span);
    app.screenshot("screens-wide");
}

fn sends_animations_after_confirmation() {
    let mut app = Harness::with_animations(true, ANIMATIONS);
    app.act(|app, cx| app.go_to(Page::Screens, cx));
    app.act(|app, cx| app.request_send_screens(cx));
    assert!(app.state(|app| matches!(app.overlay, Some(Overlay::Install))));
    app.screenshot("install-intro");
    app.act(|app, cx| app.close_installer(cx));
    assert!(app.state(|app| app.overlay.is_none()));

    app.keyboard.firmware().screens = Some(Default::default());
    app.act(|app, cx| app.request_send_screens(cx));
    assert!(app.state(|app| matches!(app.overlay, Some(Overlay::ConfirmScreens(_)))));
    app.screenshot("screens-confirm");
    let stored = |app: &Harness| app.keyboard.firmware().screens.clone().unwrap();
    assert!(stored(&app).iter().all(|screen| screen.frames.is_empty()));

    app.act(|app, cx| app.send_screens(cx));
    for _ in 0..100 {
        if app.state(|app| app.busy) {
            std::thread::sleep(Duration::from_millis(20));
            app.settle();
        }
    }
    let shown = app.state(|app| app.screens.clone());
    let shown = app.cx.update(|cx| shown.read(cx).frames.clone());
    for (screen, frames) in stored(&app).iter().zip(shown.iter()) {
        assert!(!frames.is_empty());
        let pages: Vec<_> = frames.iter().map(|frame| frame.pages()).collect();
        assert!(screen.frames == pages && screen.rate == 15);
    }
    assert!(app.state(|app| app.toast.as_ref().is_some_and(|toast| !toast.failed)));
    app.screenshot("screens-sent");
}

fn installs_the_firmware_and_restores_the_keys() {
    let mut app = Harness::new(true);
    let backups = |app: &Harness| {
        std::fs::read_dir(app.backups.path())
            .unwrap()
            .flatten()
            .filter(|entry| entry.path().extension().is_some_and(|kind| kind == "json"))
            .count()
    };
    let connect = |side| Step::Connect { side, drive: None };
    app.act(|app, cx| app.go_to(Page::Settings, cx));
    app.screenshot("settings-firmware");
    app.act(|app, cx| app.open_installer(cx));
    app.act(|app, cx| app.install_on_half(cx));
    assert!(app.state(|app| app.installer.step == Step::Intro));
    assert_eq!(backups(&app), 0);

    app.act(|app, cx| app.begin_installation(cx));
    assert_eq!(backups(&app), 1);
    assert!(app.state(|app| app.installer.step == connect(Side::Left)));
    app.act(|app, cx| app.install_on_half(cx));
    assert!(app.drives.copies.lock().unwrap().is_empty());

    app.keyboard.firmware().connected = false;
    *app.drives.drive.lock().unwrap() = Some("/Volumes/RPI-RP2".into());
    app.settle();
    app.screenshot("install-left");
    assert!(app.drives.copies.lock().unwrap().is_empty());

    *app.drives.refuses.lock().unwrap() = true;
    app.act(|app, cx| app.install_on_half(cx));
    assert!(app.state(|app| app.installer.problem.is_some()));
    *app.drives.refuses.lock().unwrap() = false;

    app.act(|app, cx| app.close_installer(cx));
    app.act(|app, cx| app.open_installer(cx));
    app.act(|app, cx| app.install_on_half(cx));
    assert_eq!(app.drives.copies.lock().unwrap().len(), 1);
    assert!(app.state(|app| matches!(app.installer.step, Step::Checking { .. })));
    {
        let mut firmware = app.keyboard.firmware();
        firmware.connected = true;
        firmware.halves_joined = false;
        firmware.screens = Some(Default::default());
        firmware.keymap[7] = 0x29;
    }
    for _ in 0..4 {
        app.settle();
    }
    assert!(app.state(|app| app.installer.step == connect(Side::Right)));

    *app.drives.drive.lock().unwrap() = Some("/Volumes/RPI-RP2".into());
    app.settle();
    app.act(|app, cx| app.install_on_half(cx));
    for _ in 0..2 {
        app.settle();
    }
    assert_eq!(app.drives.copies.lock().unwrap().len(), 2);
    assert!(app.state(|app| app.installer.step == Step::Joining));
    app.screenshot("install-join");

    app.keyboard.firmware().halves_joined = true;
    app.settle();
    assert!(app.state(|app| matches!(app.overlay, Some(Overlay::Confirm))));
    assert_eq!(app.keyboard.firmware().keymap[7], 0x29);
    app.screenshot("install-restore");
    app.act(|app, cx| app.apply(cx));
    assert_eq!(app.keyboard.firmware().keymap[7], 0x14);
    assert!(app.state(|app| !app.installer.is_running() && app.overlay.is_none()));
}

fn a_silent_half_can_be_installed_again() {
    let mut app = Harness::new(true);
    app.act(|app, cx| app.open_installer(cx));
    app.act(|app, cx| app.begin_installation(cx));
    app.keyboard.firmware().connected = false;
    *app.drives.drive.lock().unwrap() = Some("/Volumes/RPI-RP2".into());
    app.settle();
    app.act(|app, cx| app.install_on_half(cx));
    for _ in 0..30 {
        app.settle();
    }
    assert!(app.state(|app| {
        app.installer.problem.is_some()
            && app.installer.step
                == Step::Connect {
                    side: Side::Left,
                    drive: None,
                }
    }));
}

fn the_firmware_file_stays_away_from_the_saved_data() {
    let word = |block: &[u8], at: usize| u32::from_le_bytes(block[at..at + 4].try_into().unwrap());
    let blocks: Vec<_> = FIRMWARE.chunks(512).collect();
    for (index, block) in blocks.iter().enumerate() {
        assert_eq!([word(block, 0), word(block, 4)], [0x0A32_4655, 0x9E5D_5157]);
        assert_eq!(word(block, 508), 0x0AB1_6F30);
        assert_eq!(word(block, 28), 0xE48B_FF56);
        assert_eq!(
            [word(block, 20), word(block, 24)],
            [index as u32, blocks.len() as u32]
        );
        assert_eq!(word(block, 12), 0x1000_0000 + index as u32 * 256);
        assert!(word(block, 12) + word(block, 16) <= 0x1008_0000);
    }
}

fn each_screen_has_its_own_text_and_motion() {
    let mut app = Harness::with_animations(true, ANIMATIONS);
    app.keyboard.firmware().screens = Some(Default::default());
    app.keyboard.firmware().screens_version = 1;
    app.act(|app, cx| app.go_to(Page::Screens, cx));
    let screens = app.state(|app| app.screens.clone());
    app.cx.update(|cx| {
        screens.update(cx, |screens, cx| {
            screens.tool = Tool::Text;
            screens.side = Side::Right;
            for item in [Item::Layer, Item::Battery, Item::Clock, Item::Message] {
                screens.toggle_item(item, cx);
            }
            screens.set_place(Place::Bottom, cx);
            screens.set_motion(Motion::Typing, cx);
        })
    });
    app.settle();
    app.screenshot("screens-text");
    app.act(|app, cx| app.request_send_screens(cx));
    assert!(app.state(|app| matches!(app.overlay, Some(Overlay::Install))));
    app.act(|app, cx| app.close_installer(cx));

    app.keyboard.firmware().screens_version = 2;
    app.act(|app, cx| app.request_send_screens(cx));
    app.screenshot("screens-text-confirm");
    app.act(|app, cx| app.send_screens(cx));
    for _ in 0..4 {
        if app.state(|app| app.busy) {
            app.settle();
        }
    }
    let [left, right] = app.keyboard.firmware().screens.clone().unwrap();
    assert!(left.settings[..81].iter().all(|byte| *byte == 0));
    assert_eq!(right.settings[0], 1);
    assert_eq!(right.settings[76..81], [0x91; 5]);
    assert_eq!(right.settings[81..86], *b"     ");
    assert_eq!(right.values[..2], [b"B 87%".to_vec(), b"14:32".to_vec()]);
    assert!(app.state(|app| !app.busy && app.toast.as_ref().is_some_and(|toast| !toast.failed)));
}

fn hides_and_removes_library_animations() {
    let mut app = Harness::with_animations(false, ANIMATIONS);
    let mine = app.backups.path().join("library/Mine.gif");
    write_animation(&mine);
    app.act(|app, cx| app.go_to(Page::Screens, cx));
    let screens = app.state(|app| app.screens.clone());
    app.cx
        .update(|cx| screens.update(cx, |screens, cx| screens.browse(cx)));
    app.settle();
    app.cx.update(|cx| {
        screens.update(cx, |screens, cx| {
            screens.toggle_hidden(0, cx);
            screens.toggle_hidden(3, cx);
        })
    });
    app.settle();
    app.screenshot("library-hidden");
    app.cx.update(|cx| {
        screens.update(cx, |screens, cx| {
            screens.showing_hidden = true;
            screens.browse(cx);
        })
    });
    app.settle();
    let hidden = |app: &mut Harness| -> Vec<bool> {
        app.cx.update(|cx| {
            let gallery = screens.read(cx).gallery.as_ref().unwrap();
            gallery.tiles.iter().map(|tile| tile.item.hidden).collect()
        })
    };
    let before = hidden(&mut app);
    assert_eq!(before.len(), ANIMATIONS.len() + 1);
    assert!(before[0] && before[3] && before.iter().filter(|hidden| **hidden).count() == 2);
    app.screenshot("library-showing-hidden");

    let ask = |app: &mut Harness, index| {
        app.cx
            .update(|cx| screens.update(cx, |screens, cx| screens.ask_removal(index, cx)));
        app.settle();
    };
    ask(&mut app, 0);
    assert!(app.state(|app| matches!(app.overlay, Some(Overlay::RemoveAnimation(_)))));
    assert!(mine.exists());
    app.screenshot("library-remove");
    app.act(|app, cx| app.remove_animation(cx));
    assert!(!mine.exists());
    assert_eq!(hidden(&mut app).len(), ANIMATIONS.len());

    let built_in = mine.with_file_name("Built-in").join(ANIMATIONS[0].0);
    assert!(built_in.exists());
    ask(&mut app, 0);
    app.act(|app, cx| app.remove_animation(cx));
    app.cx
        .update(|cx| screens.update(cx, |screens, cx| screens.browse(cx)));
    app.settle();
    assert!(!built_in.exists());
    assert_eq!(hidden(&mut app).len(), ANIMATIONS.len() - 1);
}

fn the_picture_moves_away_from_the_text() {
    let mut app = Harness::with_animations(false, ANIMATIONS);
    app.act(|app, cx| app.go_to(Page::Screens, cx));
    let screens = app.state(|app| app.screens.clone());
    app.cx.update(|cx| {
        screens.update(cx, |screens, cx| {
            screens.side = Side::Right;
            screens.tool = Tool::Text;
            screens.show_only(&[Item::Layer, Item::Battery, Item::Clock], cx);
            screens.set_room(Room::Free, cx);
        })
    });
    app.settle();
    let lit_above = |app: &mut Harness, side: usize, limit: usize| {
        app.cx.update(|cx| {
            let frames = screens.read(cx).frames.clone();
            frames[side]
                .iter()
                .any(|frame| frame.runs().any(|(_, y, _)| y < limit))
        })
    };
    assert!(!lit_above(&mut app, 1, 44));
    assert!(lit_above(&mut app, 0, 44));
    app.screenshot("screens-beside-text");
    app.cx.update(|cx| {
        screens.update(cx, |screens, cx| {
            screens.copy_text(cx);
            screens.tool = Tool::Animation;
            screens.set_room(Room::Custom, cx);
        })
    });
    app.settle();
    assert!(!lit_above(&mut app, 0, 44));
    app.screenshot("screens-custom-area");
    app.cx.update(|cx| {
        screens.update(cx, |screens, cx| {
            screens.fine_tuning = true;
            screens.restyle(|look| look.inverted = true, cx);
        })
    });
    app.settle();
    app.screenshot("screens-fine-tuning");
}

fn layers_can_be_added_up_to_what_the_firmware_has() {
    let mut app = Harness::new(true);
    assert_eq!(app.state(|app| app.visible_layers()), 4);
    app.act(|app, cx| app.add_layer(cx));
    assert!(app.state(|app| matches!(app.overlay, Some(Overlay::Install))));

    let mut app = Harness::with_layers(16);
    assert_eq!(app.state(|app| app.visible_layers()), 4);
    app.act(|app, cx| app.add_layer(cx));
    assert_eq!(app.state(|app| (app.visible_layers(), app.layer)), (5, 4));
    app.screenshot("layers-five");
    for _ in 0..20 {
        app.act(|app, cx| app.add_layer(cx));
    }
    assert_eq!(app.state(|app| (app.visible_layers(), app.layer)), (16, 15));
    assert!(app.state(|app| app.overlay.is_none()));
    app.screenshot("layers-sixteen");
}

fn an_added_layer_can_be_removed_and_brought_back() {
    let mut app = Harness::with_layers(16);
    for _ in 0..2 {
        app.act(|app, cx| app.add_layer(cx));
    }
    let on = |layer| Slot::Control {
        layer,
        control: Control::Key { row: 1, col: 1 },
    };
    let code = |app: &mut Harness, layer| {
        app.state(|app| app.editor.as_ref().unwrap().code_at(on(layer)).unwrap())
    };
    app.act(|app, cx| {
        app.select(on(5), cx);
        app.assign(Keycode(0x09), cx);
        app.select(on(0), cx);
        app.assign(Keycode::momentary(5), cx);
    });
    app.act(|app, cx| app.remove_layer(3, cx));
    assert_eq!(app.state(|app| app.visible_layers()), 6);

    app.click(233. + 84. * 4. + 40., 51.);
    assert_eq!(app.state(|app| (app.visible_layers(), app.layer)), (6, 4));
    app.screenshot("layers-remove");
    app.click(236. + 84. * 5. - 8., 42.);
    assert_eq!(app.state(|app| (app.visible_layers(), app.layer)), (5, 4));
    assert_eq!(code(&mut app, 4), Keycode(0x09));
    assert_eq!(code(&mut app, 0), Keycode::momentary(4));
    assert!(app.state(|app| app.overlay.is_none()));

    app.press("cmd-z");
    assert_eq!(app.state(|app| app.visible_layers()), 6);
    assert_eq!(code(&mut app, 5), Keycode(0x09));
    assert_eq!(code(&mut app, 0), Keycode::momentary(5));
}

fn layers_are_named_coloured_moved_and_duplicated() {
    let mut app = Harness::with_layers(16);
    app.act(|app, cx| {
        app.change_layers(|draft| draft.set_key(1, 1, 1, Keycode(0x3A)), cx);
        app.apply(cx);
    });
    app.act(|app, cx| app.open_layer(1, cx));
    app.press("N a v");
    app.act(|app, cx| {
        app.change_layers(
            |draft| draft.edit_label(1, |label| label.tint = Tint::Blue),
            cx,
        )
    });
    app.screenshot("layer-edit");
    app.press("enter");
    assert!(app.state(|app| app.overlay.is_none()));
    assert_eq!(app.state(|app| app.layer_title(1).to_string()), "Nav");
    let shown = |app: &mut Harness| {
        app.cx.update(|cx| {
            app.view
                .read(cx)
                .screens
                .read(cx)
                .project
                .layer_names
                .clone()
        })
    };
    assert_eq!(shown(&mut app)[1], "Nav");
    assert!(app.state(|app| app.editor.as_ref().unwrap().changes().is_empty()));
    let file = app.backups.path().join("preferences/file.json");
    assert!(std::fs::read_to_string(&file).unwrap().contains("Nav"));

    app.act(|app, cx| app.duplicate_layer(1, cx));
    assert_eq!(app.state(|app| (app.layer, app.visible_layers())), (4, 5));
    assert_eq!(app.state(|app| app.layer_title(4).to_string()), "Nav");
    let layer = |app: &mut Harness, index: usize| {
        app.state(|app| app.editor.as_ref().unwrap().draft().layers[index].clone())
    };
    assert_eq!(layer(&mut app, 4), layer(&mut app, 1));
    let before = layer(&mut app, 2);
    app.act(|app, cx| app.move_layer(1, 2, cx));
    assert_eq!(app.state(|app| app.layer), 2);
    assert_eq!(app.state(|app| app.layer_title(2).to_string()), "Nav");
    assert_ne!(layer(&mut app, 2), before);
    assert_eq!(shown(&mut app)[..3], ["", "", "Nav"]);
    app.screenshot("keys-named-layers");
    app.act(|app, cx| app.move_layer(2, 0, cx));
    assert_eq!(app.state(|app| app.layer), 2);

    app.act(|app, cx| app.apply(cx));
    let saved = std::fs::read_dir(app.backups.path())
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|kind| kind == "json"))
        .max()
        .unwrap();
    let saved = monokeys_core::adapters::backup::read(&saved).unwrap();
    assert_eq!(saved.label(1).name, "Nav");
    assert_eq!(app.state(|app| app.layer_title(2).to_string()), "Nav");

    app.keyboard.firmware().connected = false;
    app.act(|_, _| {});
    app.settle();
    app.keyboard.firmware().connected = true;
    for _ in 0..4 {
        app.settle();
    }
    assert_eq!(app.state(|app| app.layer_title(2).to_string()), "Nav");
}

fn profiles_are_saved_used_replaced_and_removed() {
    let mut app = Harness::new(true);
    app.act(|app, cx| app.open_saved(SavedKind::Profiles, cx));
    app.screenshot("profiles-empty");
    app.act(|app, cx| {
        app.profile_name = "Work".into();
        app.save_profile(cx);
    });
    let saved = |app: &mut Harness| {
        app.state(|app| {
            let saved = app.saved.as_ref().unwrap().iter();
            saved
                .map(|entry| (entry.title.clone(), entry.differences))
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(saved(&mut app), [("Work".to_owned(), 0)]);
    app.press("escape");
    app.act(|app, cx| app.select(Q_KEY, cx));
    app.act(|app, cx| app.assign(Keycode(0x3A), cx));
    app.act(|app, cx| app.apply(cx));
    assert_eq!(app.keyboard.firmware().keymap[7], 0x3A);
    app.act(|app, cx| app.open_saved(SavedKind::Profiles, cx));
    assert_eq!(saved(&mut app), [("Work".to_owned(), 1)]);
    app.act(|app, cx| {
        app.expanded = Some(0);
        cx.notify();
    });
    app.screenshot("profiles");
    app.act(|app, cx| app.load_saved(0, cx));
    assert!(app.state(|app| matches!(app.overlay, Some(Overlay::Confirm))));
    assert_eq!(app.keyboard.firmware().keymap[7], 0x3A);
    app.act(|app, cx| app.apply(cx));
    assert_eq!(app.keyboard.firmware().keymap[7], 0x14);

    app.act(|app, cx| app.open_saved(SavedKind::Profiles, cx));
    app.act(|app, cx| {
        app.profile_name = "work".into();
        app.save_profile(cx);
    });
    app.screenshot("profile-replace");
    assert_eq!(
        app.state(|app| app.profiles.list()[0].1.name.clone()),
        "Work"
    );
    app.act(|app, cx| app.answer_profile_question(cx));
    assert_eq!(saved(&mut app), [("work".to_owned(), 0)]);
    app.act(|app, cx| {
        let path = app.saved.as_ref().unwrap()[0].path.clone();
        app.overlay = Some(Overlay::ProfileQuestion(ProfileQuestion::Remove {
            name: "work".into(),
            path,
        }));
        app.answer_profile_question(cx);
    });
    assert!(saved(&mut app).is_empty());
}

fn a_backup_is_restored_after_confirmation() {
    let mut app = Harness::new(true);
    app.act(|app, cx| app.select(Q_KEY, cx));
    app.act(|app, cx| app.assign(Keycode(0x3A), cx));
    app.act(|app, cx| app.apply(cx));
    app.act(|app, cx| app.go_to(Page::Settings, cx));
    app.screenshot("settings-backups");
    app.act(|app, cx| app.open_saved(SavedKind::Backups, cx));
    assert_eq!(
        app.state(|app| app.saved.as_ref().unwrap()[0].differences),
        1
    );
    app.screenshot("backups");
    app.act(|app, cx| app.load_saved(0, cx));
    assert!(app.state(|app| matches!(app.overlay, Some(Overlay::Confirm))));
    app.act(|app, cx| app.apply(cx));
    assert_eq!(app.keyboard.firmware().keymap[7], 0x14);
}

fn the_key_test_lights_up_what_is_pressed() {
    let mut app = Harness::new(true);
    app.act(|app, cx| app.open_tester(cx));
    assert!(app.state(|app| matches!(app.overlay, Some(Overlay::Unlock { started: false, .. }))));
    app.screenshot("tester-unlock");
    app.act(|app, cx| app.start_unlock(cx));
    app.keyboard.firmware().holding_unlock_keys = true;
    for _ in 0..8 {
        app.settle();
    }
    assert!(app.state(|app| matches!(app.overlay, Some(Overlay::Tester))));
    app.keyboard.firmware().pressed = vec![(1, 1)];
    app.settle();
    app.keyboard.firmware().pressed = vec![(2, 2), (2, 3)];
    app.settle();
    assert_eq!(app.state(|app| app.tester.held.clone()), [(2, 2), (2, 3)]);
    assert_eq!(app.state(|app| app.tester.seen.len()), 3);
    app.screenshot("tester");
    app.press("tab enter escape space");
    assert!(app.state(|app| matches!(app.overlay, Some(Overlay::Tester))));
    app.act(|app, cx| app.close_tester(cx));
    assert!(app.state(|app| app.overlay.is_none() && !app.is_testing()));
    assert!(!app.keyboard.firmware().unlocked);
}

fn a_layer_follows_the_app_in_front() {
    let mut app = Harness::new(true);
    app.keyboard.firmware().screens = Some(Default::default());
    *app.front.lock().unwrap() = Some(app_named("Code"));
    app.settle();
    assert_eq!(app.keyboard.firmware().followed_layer, 0);
    app.act(|app, cx| app.open_layer(2, cx));
    app.act(|app, cx| app.change_layers(|draft| draft.follow_app(2, app_named("Code")), cx));
    app.act(|app, cx| {
        app.choosing_apps = Some(vec![app_named("Code"), app_named("Notes")]);
        cx.notify();
    });
    app.screenshot("layer-apps");
    assert_eq!(app.keyboard.firmware().followed_layer, 2);
    *app.front.lock().unwrap() = Some(app_named("Notes"));
    app.settle();
    assert_eq!(app.keyboard.firmware().followed_layer, 0);
    app.press("escape");
    app.keyboard.firmware().screens_version = 4;
    app.act(|app, cx| app.open_layer(2, cx));
    app.screenshot("layer-apps-outdated");
}

fn the_layout_is_saved_as_pdf_and_png() {
    let mut app = Harness::new(true);
    app.act(|app, cx| {
        app.change_layers(
            |draft| {
                draft.edit_label(1, |label| {
                    label.name = "Navegação".into();
                    label.tint = Tint::Green;
                })
            },
            cx,
        )
    });
    app.act(|app, cx| {
        app.overlay = Some(Overlay::Sheet);
        cx.notify();
    });
    app.screenshot("sheet");
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/screenshots");
    let sheet = app.state(|app| app.sheet()).unwrap();
    assert_eq!(sheet.layers.len(), 4);
    let (pdf, png) = (folder.join("layout.pdf"), folder.join("layout.png"));
    sheet.write(&pdf).unwrap();
    sheet.write(&png).unwrap();
    assert!(std::fs::read(&pdf).unwrap().starts_with(b"%PDF"));
    assert!(std::fs::read(&png).unwrap().starts_with(b"\x89PNG"));
    assert!(sheet.write(&folder.join("missing/layout.pdf")).is_err());
}

fn finds_gifs_on_the_web_only_when_asked() {
    let mut app = Harness::new(true);
    let screens = app.state(|app| app.screens.clone());
    app.act(|app, cx| app.go_to(Page::Screens, cx));
    app.cx.update(|cx| {
        screens.update(cx, |screens, cx| {
            screens.browse(cx);
            screens.show_web(true, cx);
        })
    });
    app.settle();
    app.screenshot("web-welcome");
    assert!(app.web.asked.lock().unwrap().is_empty());

    app.cx
        .update(|cx| screens.update(cx, |screens, cx| screens.search_theme(" buddy ", cx)));
    app.settle();
    assert_eq!(*app.web.asked.lock().unwrap(), [("buddy".to_owned(), 0)]);
    let found = app.cx.update(|cx| {
        let web = &screens.read(cx).web;
        assert!(!web.searching);
        assert_eq!((web.checked, web.candidates), (17, 17));
        web.found.len()
    });
    assert!((1..=17).contains(&found));
    app.screenshot("web-results");
    app.cx
        .update(|cx| screens.update(cx, |screens, cx| screens.more_from_web(cx)));
    app.settle();
    assert_eq!(app.web.asked.lock().unwrap()[1], ("buddy".to_owned(), 1));
    assert!(app.cx.update(|cx| screens.read(cx).web.found.len()) >= found);

    app.cx
        .update(|cx| screens.update(cx, |screens, cx| screens.use_from_web(0, cx)));
    app.settle();
    app.cx.update(|cx| {
        let screens = screens.read(cx);
        assert!(screens.gallery.is_none() && !screens.on_web);
        assert_eq!(
            screens.project.panels[0].media.as_ref().unwrap().name,
            "buddy.gif"
        );
    });
    let kept = app.backups.path().join("library/Converted/buddy.gif");
    assert!(kept.is_file());

    *app.web.offline.lock().unwrap() = true;
    app.cx.update(|cx| {
        screens.update(cx, |screens, cx| {
            screens.browse(cx);
            screens.show_web(true, cx);
            screens.search_theme("cat", cx);
        })
    });
    app.settle();
    app.screenshot("web-offline");
    assert!(app.cx.update(|cx| screens.read(cx).web.problem.is_some()));
}

fn speaks_three_languages() {
    let mut app = Harness::with_animations(true, ANIMATIONS);
    assert_eq!(i18n::language(), Language::English);
    let pages = [
        (Page::Keys, "keys"),
        (Page::Macros, "macros"),
        (Page::Combos, "combos"),
        (Page::TapDance, "tap-dance"),
        (Page::Lighting, "lighting"),
        (Page::Screens, "screens"),
        (Page::Settings, "settings"),
    ];
    for (language, code) in [(Language::Portuguese, "pt"), (Language::Spanish, "es")] {
        app.act(|app, cx| app.set_language(language, cx));
        for (page, name) in pages {
            app.act(|app, cx| app.go_to(page, cx));
            app.capture(&format!("{code}-{name}"));
        }
        app.act(|app, cx| app.open_installer(cx));
        app.capture(&format!("{code}-install"));
        app.act(|app, cx| app.close_installer(cx));
    }
    let saved = std::fs::read(app.backups.path().join("preferences/file.json")).unwrap();
    assert!(String::from_utf8(saved).unwrap().contains("Spanish"));
}

fn starts_without_a_keyboard() {
    let mut app = Harness::new(false);
    assert!(app.state(|app| app.editor.is_none()));
    app.screenshot("empty");
}

const CASES: &[(&str, fn())] = &[
    (
        "installs_the_firmware_and_restores_the_keys",
        installs_the_firmware_and_restores_the_keys,
    ),
    (
        "a_silent_half_can_be_installed_again",
        a_silent_half_can_be_installed_again,
    ),
    (
        "the_firmware_file_stays_away_from_the_saved_data",
        the_firmware_file_stays_away_from_the_saved_data,
    ),
    (
        "hides_and_removes_library_animations",
        hides_and_removes_library_animations,
    ),
    (
        "the_picture_moves_away_from_the_text",
        the_picture_moves_away_from_the_text,
    ),
    (
        "layers_can_be_added_up_to_what_the_firmware_has",
        layers_can_be_added_up_to_what_the_firmware_has,
    ),
    (
        "layers_are_named_coloured_moved_and_duplicated",
        layers_are_named_coloured_moved_and_duplicated,
    ),
    (
        "profiles_are_saved_used_replaced_and_removed",
        profiles_are_saved_used_replaced_and_removed,
    ),
    (
        "a_backup_is_restored_after_confirmation",
        a_backup_is_restored_after_confirmation,
    ),
    (
        "the_key_test_lights_up_what_is_pressed",
        the_key_test_lights_up_what_is_pressed,
    ),
    (
        "a_layer_follows_the_app_in_front",
        a_layer_follows_the_app_in_front,
    ),
    (
        "the_layout_is_saved_as_pdf_and_png",
        the_layout_is_saved_as_pdf_and_png,
    ),
    (
        "finds_gifs_on_the_web_only_when_asked",
        finds_gifs_on_the_web_only_when_asked,
    ),
    ("speaks_three_languages", speaks_three_languages),
    (
        "each_screen_has_its_own_text_and_motion",
        each_screen_has_its_own_text_and_motion,
    ),
    (
        "sends_animations_after_confirmation",
        sends_animations_after_confirmation,
    ),
    (
        "picks_animations_from_the_library",
        picks_animations_from_the_library,
    ),
    (
        "remaps_a_key_and_saves_it_after_confirmation",
        remaps_a_key_and_saves_it_after_confirmation,
    ),
    (
        "macros_wait_for_the_unlock_keys",
        macros_wait_for_the_unlock_keys,
    ),
    ("typing_edits_macro_text", typing_edits_macro_text),
    (
        "lighting_previews_live_and_persists_only_on_apply",
        lighting_previews_live_and_persists_only_on_apply,
    ),
    (
        "choosing_an_effect_keeps_the_variant_of_its_family",
        choosing_an_effect_keeps_the_variant_of_its_family,
    ),
    (
        "unplugging_keeps_the_pending_edits",
        unplugging_keeps_the_pending_edits,
    ),
    (
        "clicking_the_sidebar_opens_each_page",
        clicking_the_sidebar_opens_each_page,
    ),
    (
        "animations_are_imported_edited_and_kept",
        animations_are_imported_edited_and_kept,
    ),
    ("starts_without_a_keyboard", starts_without_a_keyboard),
    (
        "an_added_layer_can_be_removed_and_brought_back",
        an_added_layer_can_be_removed_and_brought_back,
    ),
    (
        "tab_walks_the_window_and_enter_activates",
        tab_walks_the_window_and_enter_activates,
    ),
    (
        "arrows_choose_a_key_and_search_assigns_it",
        arrows_choose_a_key_and_search_assigns_it,
    ),
    (
        "tab_stays_inside_an_open_dialog",
        tab_stays_inside_an_open_dialog,
    ),
    ("sliders_answer_to_the_arrows", sliders_answer_to_the_arrows),
    (
        "the_time_to_turn_off_reaches_both_halves",
        the_time_to_turn_off_reaches_both_halves,
    ),
    (
        "converts_several_files_and_names_the_broken_one",
        converts_several_files_and_names_the_broken_one,
    ),
    (
        "examples_fill_free_slots_and_reach_a_key",
        examples_fill_free_slots_and_reach_a_key,
    ),
    (
        "the_picker_leaves_out_what_has_its_own_page",
        the_picker_leaves_out_what_has_its_own_page,
    ),
    (
        "looks_are_saved_and_removed_after_confirmation",
        looks_are_saved_and_removed_after_confirmation,
    ),
    (
        "settings_show_the_state_of_the_keyboard",
        settings_show_the_state_of_the_keyboard,
    ),
];

struct Tour {
    app: Harness,
    folder: PathBuf,
    scene: &'static str,
    shots: usize,
}

impl Tour {
    fn scene(&mut self, name: &'static str) {
        (self.scene, self.shots) = (name, 0);
    }

    fn film(&mut self, frames: usize) {
        for _ in 0..frames {
            self.app.cx.advance_clock(Duration::from_millis(66));
            self.app.cx.run_until_parked();
            self.app.draw();
            let image = self
                .app
                .cx
                .capture_screenshot(self.app.window.into())
                .unwrap();
            let name = format!("{}-{:03}.png", self.scene, self.shots);
            image.save(self.folder.join(name)).unwrap();
            self.shots += 1;
        }
    }

    fn screens(&mut self, action: impl FnOnce(&mut Screens, &mut gpui::Context<Screens>)) {
        let screens = self.app.state(|app| app.screens.clone());
        self.app.cx.update(|cx| screens.update(cx, action));
        self.app.settle();
    }
}

fn record_tour() {
    let keyboard = Simulator::with_layers(16);
    keyboard.firmware().screens = Some(Default::default());
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/tour");
    std::fs::create_dir_all(&folder).unwrap();
    let mut tour = Tour {
        app: Harness::start(keyboard, ANIMATIONS),
        folder,
        scene: "keys",
        shots: 0,
    };
    let dark = |app: &mut MonoKeys, cx: &mut gpui::Context<MonoKeys>| {
        app.theme = Theme::dark();
        cx.notify();
    };
    tour.app.act(dark);
    tour.app.act(|app, cx| {
        app.change_layers(
            |draft| {
                for (layer, name, tint) in [
                    (0, "Base", Tint::Blue),
                    (1, "Code", Tint::Green),
                    (2, "Games", Tint::Red),
                    (3, "Media", Tint::Purple),
                ] {
                    draft.edit_label(layer, |label| {
                        label.name = name.into();
                        label.tint = tint;
                    });
                }
            },
            cx,
        )
    });
    tour.film(1);
    tour.app.act(|app, cx| app.select(Q_KEY, cx));
    tour.film(1);
    tour.app.act(|app, cx| app.assign(Keycode(0x5221), cx));
    tour.film(1);
    tour.app.act(|app, cx| app.request_apply(cx));
    tour.film(1);
    tour.app.act(|app, cx| app.apply(cx));

    tour.scene("layers");
    tour.app.act(|app, cx| app.open_layer(1, cx));
    tour.film(1);
    tour.app
        .act(|app, cx| app.change_layers(|draft| draft.follow_app(1, app_named("Code")), cx));
    tour.film(1);
    tour.app.press("escape");

    tour.scene("macros");
    tour.app.act(|app, cx| app.go_to(Page::Macros, cx));
    for index in [0, 5] {
        tour.app
            .act(|app, cx| app.add_macro(recipes::macros().remove(index).content, cx));
        tour.film(1);
    }
    tour.app
        .act(|app, _| app.editor.as_mut().unwrap().discard());

    tour.scene("lighting");
    tour.app.act(|app, cx| app.go_to(Page::Lighting, cx));
    tour.film(24);

    tour.scene("screens");
    tour.app.act(|app, cx| app.go_to(Page::Screens, cx));
    tour.film(30);

    tour.scene("web");
    tour.screens(|screens, cx| {
        screens.browse(cx);
        screens.show_web(true, cx);
    });
    tour.film(1);
    tour.screens(|screens, cx| screens.search_theme("rocket", cx));
    tour.film(24);
    tour.screens(|screens, cx| screens.close_library(cx));

    tour.scene("library");
    tour.screens(|screens, cx| {
        screens.library_search = "buddy".into();
        screens.browse(cx);
    });
    tour.film(1);
    tour.screens(|screens, cx| screens.close_library(cx));

    tour.scene("profiles");
    tour.app.act(|app, cx| app.go_to(Page::Keys, cx));
    for (name, code) in [("Work", 0x3A), ("Games", 0x3B)] {
        tour.app.act(|app, cx| {
            app.select(Q_KEY, cx);
            app.assign(Keycode(code), cx);
            let draft = app.editor.as_ref().unwrap().draft().clone();
            app.profiles.save(name, &draft).unwrap();
            app.editor.as_mut().unwrap().discard();
        });
    }
    tour.app
        .act(|app, cx| app.open_saved(SavedKind::Profiles, cx));
    tour.film(1);
    tour.app.press("escape");

    tour.scene("tester");
    tour.app.keyboard.firmware().unlocked = true;
    tour.app.act(|app, cx| app.open_tester(cx));
    for (row, col) in (0..4).flat_map(|row| (0..6).map(move |col| (row, col))) {
        tour.app.keyboard.firmware().pressed = vec![(row, col)];
        for _ in 0..3 {
            tour.app.cx.advance_clock(Duration::from_millis(30));
            tour.app.cx.run_until_parked();
        }
        tour.film(1);
    }
    tour.app.act(|app, cx| app.close_tester(cx));

    tour.scene("settings");
    tour.app.act(|app, cx| app.go_to(Page::Settings, cx));
    tour.film(1);
}

fn run_in_processes() -> usize {
    let executable = std::env::current_exe().unwrap();
    let children: Vec<_> = CASES
        .iter()
        .map(|(name, _)| (name, Command::new(&executable).arg(name).spawn().unwrap()))
        .collect();
    children
        .into_iter()
        .filter_map(|(name, mut child)| {
            let passed = child.wait().unwrap().success();
            println!("{name} ... {}", if passed { "ok" } else { "FAILED" });
            (!passed).then_some(())
        })
        .count()
}

fn main() {
    let requested = std::env::args()
        .nth(1)
        .filter(|name| !name.starts_with('-'));
    match requested {
        Some(requested) if requested == "tour" => record_tour(),
        Some(requested) => {
            let (_, case) = CASES
                .iter()
                .find(|(name, _)| *name == requested)
                .expect("unknown interface test");
            case();
            let missing = i18n::missing();
            assert!(missing.is_empty(), "without translation: {missing:#?}");
        }
        None => {
            let failures = run_in_processes();
            println!("{} interface tests, {failures} failed", CASES.len());
            std::process::exit(failures.min(1) as i32);
        }
    }
}
