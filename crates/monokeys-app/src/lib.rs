pub mod animations;
pub mod app;
mod gallery;
mod glass;
pub mod i18n;
pub mod icons;
pub mod installer;
mod keyboard_view;
mod layers;
pub mod mac_apps;
pub mod navigation;
mod overlays;
mod pages;
mod picker;
pub mod saved;
pub mod screens;
pub mod sheet;
pub mod tester;
mod text_input;
mod texts;
pub mod theme;
pub mod web;
mod widgets;

use crate::i18n::t;
use app::{ApplyChanges, DismissOverlay, ExportBackup, ImportBackup, MonoKeys, Quit, Redo, Undo};
use gpui::{
    App, Bounds, KeyBinding, Menu, MenuItem, TaskExt, TitlebarOptions, WindowBackgroundAppearance,
    WindowBounds, WindowOptions, point, prelude::*, px, size,
};
use gpui_platform::application;
use navigation::{FocusNext, FocusPrevious};
use std::sync::Arc;

pub fn menus() -> [Menu; 3] {
    [
        Menu::new("MonoKeys").items([MenuItem::action(t("Quit MonoKeys"), Quit)]),
        Menu::new(t("File")).items([
            MenuItem::action(t("Apply to Keyboard…"), ApplyChanges),
            MenuItem::separator(),
            MenuItem::action(t("Import Backup…"), ImportBackup),
            MenuItem::action(t("Export Backup…"), ExportBackup),
        ]),
        Menu::new(t("Edit")).items([
            MenuItem::action(t("Undo"), Undo),
            MenuItem::action(t("Redo"), Redo),
        ]),
    ]
}

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", FocusNext, None),
        KeyBinding::new("shift-tab", FocusPrevious, None),
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-s", ApplyChanges, None),
        KeyBinding::new("cmd-z", Undo, None),
        KeyBinding::new("cmd-shift-z", Redo, None),
        KeyBinding::new("cmd-o", ImportBackup, None),
        KeyBinding::new("cmd-e", ExportBackup, None),
        KeyBinding::new("escape", DismissOverlay, None),
    ]);
}

pub fn run() {
    application()
        .with_assets(icons::Assets)
        .run(|cx: &mut App| {
            bind_keys(cx);
            cx.on_action(|_: &Quit, cx| cx.quit());
            i18n::set_language(app::platform().preferences.load().language);
            cx.set_menus(menus());
            cx.on_window_closed(|cx, _| cx.quit()).detach();
            let bounds = Bounds::centered(None, size(px(1240.), px(820.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(1060.), px(720.))),
                window_background: WindowBackgroundAppearance::Transparent,
                titlebar: Some(TitlebarOptions {
                    title: Some("MonoKeys".into()),
                    appears_transparent: true,
                    traffic_light_position: Some(point(px(20.), px(20.))),
                }),
                ..Default::default()
            };
            cx.open_window(options, |window, cx| {
                cx.new(|cx| {
                    MonoKeys::new(
                        Arc::new(app::connect),
                        Arc::new(app::studio()),
                        app::platform(),
                        window,
                        cx,
                    )
                })
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
