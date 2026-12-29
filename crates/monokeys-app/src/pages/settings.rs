use super::page;
use crate::{
    app::{Health, MonoKeys},
    i18n::{self, t},
    icons::{Icon, icon},
    navigation::Navigable,
    saved::SavedKind,
    widgets::{ButtonKind, button, card, group, heading, section, stepper, tab, toggle},
};
use gpui::{AnyElement, Context, Div, FontWeight, SharedString, div, prelude::*, px, relative};
use monokeys_core::{
    adapters::preferences::Language,
    domain::{
        layout::Control,
        port::DeviceInfo,
        snapshot::{SETTINGS, SettingGroup, SettingKind, SettingSpec, Snapshot},
    },
    usecase::broadcast::LATEST,
};

const MINIATURE_UNIT: f32 = 15.;
const FACT_COLUMNS: u16 = 4;

fn row(title: impl Into<SharedString>, detail: Div, control: impl IntoElement) -> Div {
    div()
        .py_1()
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(div().font_weight(FontWeight::MEDIUM).child(t(title)))
                .child(detail.text_size(px(11.5)).line_height(px(15.))),
        )
        .child(control)
}

impl MonoKeys {
    fn set_setting(&mut self, id: u16, value: u16, cx: &mut Context<Self>) {
        if let Some(editor) = self.editor.as_mut() {
            editor.edit(|draft| {
                draft.settings.insert(id, value);
            });
            cx.notify();
        }
    }

    fn note(&self, text: impl Into<SharedString>) -> Div {
        div().text_color(self.theme.muted).child(t(text))
    }

    fn setting_row(&self, spec: &SettingSpec, value: u16, cx: &Context<Self>) -> Div {
        let id = spec.id;
        let steps = |shown: String, step: u16, max: u16| {
            stepper(
                &self.theme,
                "setting-step",
                id as usize,
                shown,
                cx.listener(move |this, _, _, cx| {
                    this.set_setting(id, value.saturating_sub(step), cx)
                }),
                cx.listener(move |this, _, _, cx| {
                    this.set_setting(id, value.saturating_add(step).min(max), cx)
                }),
            )
            .into_any_element()
        };
        let control = match spec.kind {
            SettingKind::Toggle => toggle(
                &self.theme,
                ("setting", id as usize),
                value & 1 != 0,
                cx.listener(move |this, _, _, cx| this.set_setting(id, value ^ 1, cx)),
            )
            .into_any_element(),
            SettingKind::Milliseconds { step, max } => steps(format!("{value} ms"), step, max),
            SettingKind::Number { step, max } => steps(value.to_string(), step, max),
        };
        row(spec.title, self.note(spec.detail), control)
    }

    fn setting_group(
        &self,
        title: &'static str,
        wanted: SettingGroup,
        draft: &Snapshot,
        cx: &Context<Self>,
    ) -> Option<Div> {
        let rows: Vec<_> = SETTINGS
            .iter()
            .filter(|spec| spec.group == wanted)
            .filter_map(|spec| Some(self.setting_row(spec, *draft.settings.get(&spec.id)?, cx)))
            .collect();
        (!rows.is_empty()).then(|| self.titled(title, rows))
    }

    fn titled(&self, title: &'static str, rows: Vec<Div>) -> Div {
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap_2()
            .child(section(&self.theme, title))
            .child(group(&self.theme, rows))
    }

    fn keyboard_card(&self, info: &DeviceInfo, draft: &Snapshot) -> Div {
        let theme = self.theme;
        let count = |wanted: fn(&Control) -> bool| {
            info.definition
                .placements
                .iter()
                .filter(|placement| wanted(&placement.control))
                .count()
        };
        let keys = count(|control| matches!(control, Control::Key { .. }));
        let mut facts = vec![
            ("Keys", keys.to_string()),
            ("Knobs", info.definition.encoder_count().to_string()),
            (
                "Matrix",
                format!("{} × {}", info.definition.rows, info.definition.cols),
            ),
        ];
        if let Some(usb) = &info.usb {
            facts.push(("USB", format!("{:04X}:{:04X}", usb.vendor, usb.product)));
            facts.push((
                "Revision",
                format!("{:x}.{:02x}", usb.release >> 8, usb.release & 0xFF),
            ));
        }
        facts.push((
            "Protocol",
            format!("Vial {} · VIA {}", info.vial_protocol, info.via_protocol),
        ));
        facts.push(("Identifier", format!("{:016X}", info.uid)));
        let maker = info
            .usb
            .as_ref()
            .map(|usb| usb.manufacturer.clone())
            .filter(|maker| !maker.is_empty());
        let facts = facts.into_iter().map(|(label, value)| {
            div()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(theme.muted)
                        .child(t(label)),
                )
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .truncate()
                        .child(value),
                )
        });
        let used = |list: usize, total: usize| (list, total);
        let bytes = monokeys_core::domain::macros::encoded_size(&draft.macros).unwrap_or(0);
        let meters = [
            (
                "Layers",
                used(
                    self.editor.as_ref().map_or(0, |e| e.used_layers()),
                    info.layers.into(),
                ),
            ),
            (
                "Macros",
                used(
                    draft
                        .macros
                        .iter()
                        .filter(|steps| !steps.is_empty())
                        .count(),
                    info.macro_count.into(),
                ),
            ),
            ("Macro memory", used(bytes, info.macro_capacity.into())),
            (
                "Combos",
                used(
                    draft
                        .combos
                        .iter()
                        .filter(|combo| **combo != Default::default())
                        .count(),
                    info.combo_count.into(),
                ),
            ),
            (
                "Tap dances",
                used(
                    draft
                        .tap_dances
                        .iter()
                        .filter(|entry| {
                            [
                                entry.on_tap,
                                entry.on_hold,
                                entry.on_double_tap,
                                entry.on_tap_hold,
                            ]
                            .iter()
                            .any(|code| !code.is_none())
                        })
                        .count(),
                    info.tap_dance_count.into(),
                ),
            ),
        ]
        .map(|(label, (value, total))| {
            let share = value as f32 / total.max(1) as f32;
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .text_size(px(11.5))
                        .child(div().text_color(theme.muted).child(t(label)))
                        .child(
                            div()
                                .font_weight(FontWeight::MEDIUM)
                                .child(format!("{value}/{total}")),
                        ),
                )
                .child(
                    div()
                        .h(px(5.))
                        .rounded_full()
                        .bg(theme.control_hover)
                        .child(div().h_full().w(relative(share.min(1.))).rounded_full().bg(
                            if share > 0.9 && label == "Macro memory" {
                                theme.changed
                            } else {
                                theme.accent
                            },
                        )),
                )
        });
        card(&theme)
            .flex_none()
            .flex()
            .flex_col()
            .gap_5()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_6()
                    .child(self.unlock_diagram(&[], MINIATURE_UNIT))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_3()
                            .child(
                                div()
                                    .flex()
                                    .items_baseline()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_size(px(20.))
                                            .font_weight(FontWeight::BOLD)
                                            .child(info.definition.name.clone()),
                                    )
                                    .children(
                                        maker.map(|maker| {
                                            div().text_color(theme.muted).child(maker)
                                        }),
                                    ),
                            )
                            .child(div().grid().grid_cols(FACT_COLUMNS).gap_3().children(facts)),
                    ),
            )
            .child(div().h(px(1.)).w_full().bg(theme.border))
            .child(div().flex().gap_5().children(meters))
    }

    fn app_group(&self, cx: &Context<Self>) -> Div {
        let theme = self.theme;
        let languages = Language::ALL.map(|language| {
            tab(
                &theme,
                language.title(),
                language.title(),
                i18n::language() == language,
                cx.listener(move |this, _, _, cx| this.set_language(language, cx)),
            )
        });
        let folder = self.backups.clone();
        let saved = self.health.as_ref().map_or(0, |health| health.backups);
        self.titled(
            "App and backups",
            vec![
                row(
                    "Language of the app",
                    self.note("Changes right away"),
                    div().flex().children(languages),
                ),
                row(
                    "Automatic backups",
                    self.note(format!("{saved} saved. One is made before each change")),
                    div()
                        .flex()
                        .gap_2()
                        .child(button(
                            &theme,
                            "back-up",
                            None,
                            "Back up now",
                            ButtonKind::Plain,
                            cx.listener(|this, _, _, cx| this.back_up(cx)),
                        ))
                        .when(saved > 0, |buttons| {
                            buttons
                                .child(button(
                                    &theme,
                                    "restore-backup",
                                    None,
                                    "Restore…",
                                    ButtonKind::Plain,
                                    cx.listener(|this, _, _, cx| {
                                        this.open_saved(SavedKind::Backups, cx)
                                    }),
                                ))
                                .child(button(
                                    &theme,
                                    "open-backups",
                                    Some(Icon::Folder),
                                    "Open",
                                    ButtonKind::Plain,
                                    move |_, _, cx| cx.open_with_system(&folder),
                                ))
                        }),
                ),
                row(
                    "Profiles",
                    self.note("Whole layouts to switch between"),
                    button(
                        &theme,
                        "settings-profiles",
                        None,
                        "Open…",
                        ButtonKind::Plain,
                        cx.listener(|this, _, _, cx| this.open_saved(SavedKind::Profiles, cx)),
                    ),
                ),
                row(
                    "Key test",
                    self.note("Lights up each key you press"),
                    button(
                        &theme,
                        "test-keys",
                        None,
                        "Test keys…",
                        ButtonKind::Plain,
                        cx.listener(|this, _, _, cx| this.open_tester(cx)),
                    ),
                ),
                row(
                    "Configuration file",
                    self.note("Keys, macros, combos, tap dances, lights and timing"),
                    div()
                        .flex()
                        .gap_2()
                        .child(button(
                            &theme,
                            "settings-import",
                            None,
                            "Import…",
                            ButtonKind::Plain,
                            cx.listener(|this, _, _, cx| this.import(cx)),
                        ))
                        .child(button(
                            &theme,
                            "settings-export",
                            None,
                            "Export…",
                            ButtonKind::Plain,
                            cx.listener(|this, _, _, cx| this.export(cx)),
                        )),
                ),
            ],
        )
    }

    fn firmware_group(&self, cx: &Context<Self>) -> Div {
        let theme = self.theme;
        let half = |title: &'static str, side: usize| {
            let status = self
                .health
                .as_ref()
                .and_then(|health: &Health| health.screens[side]);
            let (mark, text) = match status {
                Some(status) if status.frames > 0 => (
                    theme.success,
                    format!(
                        "Version {} · {} frames at {} fps",
                        status.version, status.frames, status.rate
                    ),
                ),
                Some(status) => (
                    theme.success,
                    format!("Version {} · no animation", status.version),
                ),
                None => (theme.muted, "No answer from the screen".to_owned()),
            };
            row(
                title,
                self.note(text),
                div().size(px(8.)).rounded_full().bg(mark),
            )
        };
        let oldest = self
            .health
            .iter()
            .flat_map(|health| health.screens.iter().flatten())
            .map(|status| status.version)
            .min();
        let (detail, kind) = match oldest {
            Some(version) if version >= LATEST => {
                ("Up to date on the halves that answered", ButtonKind::Plain)
            }
            Some(_) => ("A newer version is available", ButtonKind::Primary),
            None => (
                "Lets the screens receive animations and text",
                ButtonKind::Plain,
            ),
        };
        self.titled(
            "Firmware and screens",
            vec![
                half("Left screen", 0),
                half("Right screen", 1),
                row(
                    "MonoKeys firmware",
                    self.note(detail),
                    button(
                        &theme,
                        "open-installer",
                        None,
                        if self.installer.is_running() {
                            "Continue Installation…"
                        } else {
                            "Install Firmware…"
                        },
                        kind,
                        cx.listener(|this, _, _, cx| this.open_installer(cx)),
                    ),
                ),
            ],
        )
    }

    fn key_overrides_group(&self, draft: &Snapshot, cx: &Context<Self>) -> Option<Div> {
        if draft.key_overrides.is_empty() {
            return None;
        }
        let theme = self.theme;
        let active_count = draft
            .key_overrides
            .iter()
            .filter(|ov| ov.is_enabled() && !ov.trigger.is_none())
            .count();
        let mut rows: Vec<Div> = vec![row(
            "Shift + Backspace → Delete",
            self.note("Quick preset in first free slot"),
            button(
                &theme,
                "preset-ko-del",
                None,
                "Add preset",
                ButtonKind::Plain,
                cx.listener(|this, _, _, cx| {
                    if let Some(editor) = this.editor.as_mut() {
                        editor.edit(|draft| {
                            if let Some(slot) = draft
                                .key_overrides
                                .iter_mut()
                                .find(|ov| ov.trigger.is_none())
                            {
                                slot.trigger = monokeys_core::domain::keycode::Keycode(0x002A); // KC_BSPC
                                slot.replacement = monokeys_core::domain::keycode::Keycode(0x004C); // KC_DEL
                                slot.trigger_mods = 0x22; // Left/Right Shift
                                slot.suppressed_mods = 0x22;
                                slot.layers = 0xFFFF;
                                slot.set_enabled(true);
                            }
                        });
                        cx.notify();
                    }
                }),
            ),
        )];
        for (index, ov) in draft.key_overrides.iter().enumerate() {
            if ov.trigger.is_none() && ov.replacement.is_none() {
                continue;
            }
            let enabled = ov.is_enabled();
            let desc = format!(
                "{} → {}",
                ov.trigger.description(),
                ov.replacement.description()
            );
            rows.push(row(
                "Key override",
                self.note(desc),
                toggle(
                    &theme,
                    ("ko-toggle", index),
                    enabled,
                    cx.listener(move |this, _, _, cx| {
                        if let Some(editor) = this.editor.as_mut() {
                            editor.edit(|draft| {
                                if let Some(slot) = draft.key_overrides.get_mut(index) {
                                    slot.set_enabled(!slot.is_enabled());
                                }
                            });
                            cx.notify();
                        }
                    }),
                ),
            ));
        }
        let count_note = format!("{active_count}/{} active", draft.key_overrides.len());
        Some(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(section(&theme, "Key overrides"))
                        .child(self.note(count_note)),
                )
                .child(group(&theme, rows)),
        )
    }

    pub fn settings_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let (Some(info), Some(editor)) = (&self.info, &self.editor) else {
            return div().into_any_element();
        };
        let draft = editor.draft();
        let column = || div().flex_1().min_w_0().flex().flex_col().gap_5();
        page()
            .id("settings")
            .scrolls_to_focus("settings")
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_between()
                    .child(heading(
                        &theme,
                        "Settings",
                        "Your keyboard, how it reacts and this app",
                    ))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_color(theme.muted)
                            .child(icon(Icon::Keyboard, 16., theme.muted))
                            .child(concat!("MonoKeys ", env!("CARGO_PKG_VERSION"))),
                    ),
            )
            .child(self.keyboard_card(info, draft))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_start()
                    .gap_5()
                    .pb_16()
                    .child(
                        column()
                            .children(self.setting_group(
                                "Tap or hold",
                                SettingGroup::Holds,
                                draft,
                                cx,
                            ))
                            .children(self.setting_group(
                                "Mouse keys",
                                SettingGroup::Mouse,
                                draft,
                                cx,
                            )),
                    )
                    .child(
                        column()
                            .child(self.app_group(cx))
                            .child(self.firmware_group(cx))
                            .children(self.setting_group("Typing", SettingGroup::Typing, draft, cx))
                            .children(self.key_overrides_group(draft, cx)),
                    ),
            )
            .into_any_element()
    }
}
