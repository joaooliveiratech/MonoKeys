use crate::i18n::t;
use crate::icons::Icon;
use crate::{
    app::{MonoKeys, Overlay, UNLOCK_STEPS, UnlockReason},
    screens::{Delivery, duration},
    theme::{SPRING, SPRING_SOFT},
    widgets::{ButtonKind, button, text_field},
};
use gpui::{
    AnimationExt, AnyElement, Context, Div, FontWeight, KeyDownEvent, SpringAnimation, Window, div,
    prelude::*, px, relative,
};
use monokeys_core::domain::{
    caption::Motion,
    layout::Control,
    lighting::effect_name,
    screen::{NEVER_SLEEP, Side},
    snapshot::{Change, SETTINGS},
};
use std::sync::atomic::Ordering;

const LISTED_CHANGES: usize = 8;

pub fn describe(change: &Change) -> String {
    match change {
        Change::Key {
            layer,
            row,
            col,
            code,
        } => {
            format!(
                "Layer {layer} · key {row},{col} becomes {}",
                code.description()
            )
        }
        Change::Encoder {
            layer,
            index,
            clockwise,
            code,
        } => {
            let direction = if *clockwise { "↻" } else { "↺" };
            format!(
                "Layer {layer} · knob {} {direction} becomes {}",
                index + 1,
                code.description()
            )
        }
        Change::TapDance { index, .. } => format!("Tap dance {index}"),
        Change::Combo { index, .. } => format!("Combo {}", index + 1),
        Change::KeyOverride { index, .. } => format!("Key override {}", index + 1),
        Change::Setting { id, value } => {
            let title = SETTINGS
                .iter()
                .find(|spec| spec.id == *id)
                .map_or("Setting", |spec| spec.title);
            format!("{title} becomes {value}")
        }
        Change::Macros(_) => "Macros (needs the keyboard unlocked)".into(),
        Change::Lighting(light) => format!("Lighting becomes {}", effect_name(light.effect)),
    }
}

impl MonoKeys {
    pub fn pending_bar(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let theme = self.theme;
        let count = self
            .editor
            .as_ref()
            .map_or(0, |editor| editor.changes().len());
        if count == 0 && !self.busy {
            return None;
        }
        let sending = self
            .sending
            .as_ref()
            .map(|percent| percent.load(Ordering::Relaxed));
        let label = match (self.busy, count) {
            _ if sending.is_some() => {
                format!("Sending to the screens… {}%", sending.unwrap_or_default())
            }
            (true, 0) => "Talking to the keyboard…".to_string(),
            (true, _) => "Saving to the keyboard…".to_string(),
            (false, 1) => "1 unsaved change".to_string(),
            (false, count) => format!("{count} unsaved changes"),
        };
        Some(
            div()
                .absolute()
                .right(px(28.))
                .occlude()
                .flex()
                .items_center()
                .gap_3()
                .pl_5()
                .pr_2()
                .h(px(46.))
                .rounded_full()
                .bg(theme.elevated)
                .border_1()
                .border_color(theme.border)
                .shadow(theme.floating_shadow())
                .child(div().font_weight(FontWeight::MEDIUM).child(t(label)))
                .when(!self.busy, |bar| {
                    bar.child(button(
                        &theme,
                        "discard",
                        None,
                        "Discard",
                        ButtonKind::Plain,
                        cx.listener(|this, _, _, cx| this.discard(cx)),
                    ))
                    .child(button(
                        &theme,
                        "apply",
                        None,
                        "Apply…",
                        ButtonKind::Primary,
                        cx.listener(|this, _, _, cx| this.request_apply(cx)),
                    ))
                })
                .with_spring(
                    "pending-bar",
                    SpringAnimation::new(SPRING_SOFT).to(px(26.)).from(px(-60.)),
                    |bar, bottom| bar.bottom(bottom),
                )
                .into_any_element(),
        )
    }

    pub fn toast_layer(&self) -> Option<AnyElement> {
        let theme = self.theme;
        let toast = self.toast.clone()?;
        Some(
            div()
                .absolute()
                .left_0()
                .w_full()
                .flex()
                .justify_center()
                .child(
                    div()
                        .max_w(px(560.))
                        .px_5()
                        .py_2()
                        .rounded_full()
                        .bg(theme.elevated)
                        .border_1()
                        .border_color(if toast.failed {
                            theme.danger
                        } else {
                            theme.border
                        })
                        .shadow(theme.floating_shadow())
                        .child(toast.message),
                )
                .with_spring(
                    ("toast", toast.id),
                    SpringAnimation::new(SPRING).to(px(24.)).from(px(-50.)),
                    |toast, top| toast.top(top),
                )
                .into_any_element(),
        )
    }

    pub fn overlay_layer(&self, window: &Window, cx: &Context<Self>) -> Option<AnyElement> {
        let theme = self.theme;
        let panel = match self.overlay.as_ref()? {
            Overlay::Confirm => self.confirm_panel(cx),
            Overlay::Install => self.install_panel(cx),
            Overlay::ConfirmScreens(delivery) => self.confirm_screens_panel(delivery, cx),
            Overlay::RemoveAnimation(animation) => self.remove_animation_panel(&animation.name, cx),
            Overlay::RenameAnimation(animation) => {
                self.rename_animation_panel(&animation.name, window, cx)
            }
            Overlay::RemoveLook(_) => self.remove_look_panel(cx),
            Overlay::Layer(layer) => self.layer_panel(*layer, window, cx),
            Overlay::Saved(kind) => self.saved_panel(*kind, window, cx),
            Overlay::ProfileQuestion(question) => self.profile_question_panel(question, cx),
            Overlay::Tester => self.tester_panel(cx),
            Overlay::Sheet => self.sheet_panel(cx),
            Overlay::Unlock {
                keys,
                started,
                remaining,
            } => self.unlock_panel(keys, *started, *remaining, cx),
        };
        Some(
            div()
                .absolute()
                .inset_0()
                .occlude()
                .bg(theme.scrim)
                .flex()
                .items_center()
                .justify_center()
                .child(
                    panel
                        .track_focus(&self.overlay_focus)
                        .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                            if event.keystroke.key == "enter"
                                && !event.is_held
                                && this.overlay_focus.is_focused(window)
                            {
                                this.confirm_overlay(cx);
                            }
                        }))
                        .relative()
                        .p_6()
                        .flex()
                        .flex_col()
                        .gap_4()
                        .rounded(px(26.))
                        .bg(theme.elevated)
                        .border_1()
                        .border_color(theme.border)
                        .shadow(theme.floating_shadow())
                        .with_spring(
                            "panel",
                            SpringAnimation::new(SPRING).to(px(0.)).from(px(40.)),
                            |panel, offset| panel.top(offset),
                        ),
                )
                .into_any_element(),
        )
    }

    fn rename_animation_panel(&self, name: &str, window: &Window, cx: &Context<Self>) -> Div {
        let theme = self.theme;
        let valid = !name.trim().is_empty();
        div()
            .w(px(420.))
            .child(title("Rename animation"))
            .child(text_field(
                &theme,
                "rename-animation-field",
                &self.rename_focus,
                name,
                t("New name"),
                window,
                cx.listener(|this, event: &KeyDownEvent, _, cx| {
                    if event.keystroke.key == "enter" {
                        cx.stop_propagation();
                        this.confirm_rename(cx);
                        return;
                    }
                    if event.keystroke.key == "escape" {
                        cx.stop_propagation();
                        this.overlay = None;
                        cx.notify();
                        return;
                    }
                    let focus = this.rename_focus.clone();
                    if let Some(Overlay::RenameAnimation(animation)) = this.overlay.as_mut()
                        && MonoKeys::edit_text(&mut animation.name, &focus, event, cx, false)
                    {
                        cx.stop_propagation();
                        cx.notify();
                    }
                }),
            ))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(button(
                        &theme,
                        "cancel-rename",
                        None,
                        "Cancel",
                        ButtonKind::Plain,
                        cx.listener(|this, _, _, cx| {
                            this.overlay = None;
                            cx.notify();
                        }),
                    ))
                    .when(valid, |row| {
                        row.child(button(
                            &theme,
                            "confirm-rename",
                            None,
                            "Rename",
                            ButtonKind::Primary,
                            cx.listener(|this, _, _, cx| this.confirm_rename(cx)),
                        ))
                    }),
            )
    }

    fn remove_animation_panel(&self, name: &str, cx: &Context<Self>) -> Div {
        let theme = self.theme;
        div()
            .w(px(420.))
            .child(title("Remove from the library?"))
            .child(div().font_weight(FontWeight::MEDIUM).child(name.to_owned()))
            .child(div().text_color(theme.muted).child(t(
                "The file goes to the Trash. A screen that already uses it does not change.",
            )))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(button(
                        &theme,
                        "cancel-removal",
                        None,
                        "Cancel",
                        ButtonKind::Plain,
                        cx.listener(|this, _, _, cx| {
                            this.overlay = None;
                            cx.notify();
                        }),
                    ))
                    .child(button(
                        &theme,
                        "confirm-removal",
                        Some(Icon::Trash),
                        "Remove",
                        ButtonKind::Danger,
                        cx.listener(|this, _, _, cx| this.remove_animation(cx)),
                    )),
            )
    }

    fn remove_look_panel(&self, cx: &Context<Self>) -> Div {
        let theme = self.theme;
        div()
            .w(px(380.))
            .child(title("Remove this saved look?"))
            .child(
                div()
                    .text_color(theme.muted)
                    .child(t("The lights on the keyboard do not change.")),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(button(
                        &theme,
                        "cancel-look",
                        None,
                        "Cancel",
                        ButtonKind::Plain,
                        cx.listener(|this, _, _, cx| {
                            this.overlay = None;
                            cx.notify();
                        }),
                    ))
                    .child(button(
                        &theme,
                        "confirm-look",
                        Some(Icon::Trash),
                        "Remove",
                        ButtonKind::Danger,
                        cx.listener(|this, _, _, cx| this.remove_look(cx)),
                    )),
            )
    }

    fn confirm_panel(&self, cx: &Context<Self>) -> Div {
        let theme = self.theme;
        let changes = self
            .editor
            .as_ref()
            .map_or(&[][..], |editor| editor.changes());
        let hidden = changes.len().saturating_sub(LISTED_CHANGES);
        div()
            .w(px(440.))
            .child(title("Apply to the keyboard?"))
            .child(
                div()
                    .text_color(theme.muted)
                    .child(t("The current configuration is backed up first.")),
            )
            .child(
                div()
                    .p_3()
                    .rounded(px(12.))
                    .bg(theme.card)
                    .flex()
                    .flex_col()
                    .gap_1()
                    .children(
                        changes
                            .iter()
                            .take(LISTED_CHANGES)
                            .map(|change| t(describe(change))),
                    )
                    .when(hidden > 0, |list| {
                        list.child(
                            div()
                                .text_color(theme.muted)
                                .child(t(format!("and {hidden} more"))),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(button(
                        &theme,
                        "cancel",
                        None,
                        "Cancel",
                        ButtonKind::Plain,
                        cx.listener(|this, _, _, cx| {
                            this.overlay = None;
                            cx.notify();
                        }),
                    ))
                    .child(button(
                        &theme,
                        "confirm",
                        None,
                        "Apply",
                        ButtonKind::Primary,
                        cx.listener(|this, _, _, cx| this.apply(cx)),
                    )),
            )
    }

    fn confirm_screens_panel(&self, delivery: &Delivery, cx: &Context<Self>) -> Div {
        let theme = self.theme;
        let lines = Side::ALL.map(|side| {
            let (count, rate) = (delivery.frames[side.index()].len(), delivery.rate);
            let settings = &delivery.settings[side.index()];
            let mut content = if count == 0 {
                t("no animation")
            } else {
                let seconds = count as f32 / f32::from(rate);
                t(format!("{count} frames, {seconds:.1} s at {rate} fps"))
            };
            if settings.has_text() {
                content = t(format!("{content}, with text"));
            }
            if count > 1 && settings.motion == Motion::Typing {
                content = t(format!("{content}, only while typing"));
            }
            t(format!("{} screen: {content}", side.title()))
        });
        let sleep = match delivery.settings[0].sleep_seconds {
            NEVER_SLEEP => t("The screens never turn off"),
            seconds => t(format!(
                "The screens turn off after {} without use",
                duration(seconds)
            )),
        };
        div()
            .w(px(440.))
            .child(title("Send to the screens?"))
            .child(div().text_color(theme.muted).child(t(
                "This replaces what is stored on both halves. Leave the cables connected until it ends.",
            )))
            .child(
                div()
                    .p_3()
                    .rounded(px(12.))
                    .bg(theme.card)
                    .flex()
                    .flex_col()
                    .gap_1()
                    .children(lines)
                    .child(sleep),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(button(
                        &theme,
                        "cancel",
                        None,
                        "Cancel",
                        ButtonKind::Plain,
                        cx.listener(|this, _, _, cx| {
                            this.overlay = None;
                            cx.notify();
                        }),
                    ))
                    .child(button(
                        &theme,
                        "confirm-screens",
                        None,
                        "Send",
                        ButtonKind::Primary,
                        cx.listener(|this, _, _, cx| this.send_screens(cx)),
                    )),
            )
    }

    fn sheet_panel(&self, cx: &Context<Self>) -> Div {
        let theme = self.theme;
        let save = |id: &'static str, label: &'static str, extension: &'static str| {
            button(
                &theme,
                id,
                None,
                label,
                ButtonKind::Primary,
                cx.listener(move |this, _, _, cx| this.save_sheet(extension, cx)),
            )
        };
        div()
            .w(px(440.))
            .child(title("Save the layout to read or print"))
            .child(div().text_color(theme.muted).child(t(
                "Every layer on the page, with its name and colour. The PDF has two layers per page.",
            )))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(button(
                        &theme,
                        "cancel",
                        None,
                        "Cancel",
                        ButtonKind::Plain,
                        cx.listener(|this, _, _, cx| {
                            this.overlay = None;
                            cx.notify();
                        }),
                    ))
                    .child(save("save-png", "Save PNG…", "png"))
                    .child(save("save-pdf", "Save PDF…", "pdf")),
            )
    }

    fn unlock_panel(
        &self,
        keys: &[(u8, u8)],
        started: bool,
        remaining: u8,
        cx: &Context<Self>,
    ) -> Div {
        let theme = self.theme;
        let names: Vec<_> = keys
            .iter()
            .filter_map(|(row, col)| {
                let control = Control::Key {
                    row: *row,
                    col: *col,
                };
                let slot = monokeys_core::usecase::editor::Slot::Control { layer: 0, control };
                let editor = self.editor.as_ref()?;
                Some(editor.code_at(slot)?.tap_label())
            })
            .collect();
        let done = 1. - f32::from(remaining.min(UNLOCK_STEPS)) / f32::from(UNLOCK_STEPS);
        let detail = if started {
            "Keep holding every highlighted key until the bar fills. To give up, unplug the USB cable."
        } else if self.unlock_reason == UnlockReason::Test {
            "The firmware only tells which keys are pressed while it is unlocked. After you start, the keyboard waits until the highlighted keys are held together."
        } else {
            "Macros are protected by the firmware. After you start, the keyboard waits until the highlighted keys are held together."
        };
        div()
            .w(px(520.))
            .child(title("Unlock the keyboard"))
            .child(div().text_color(theme.muted).child(t(detail)))
            .child(
                div()
                    .flex()
                    .justify_center()
                    .child(self.unlock_diagram(keys, 26.)),
            )
            .child(
                div()
                    .text_center()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(names.join("   ·   ")),
            )
            .child(if started {
                div()
                    .h(px(8.))
                    .w_full()
                    .rounded_full()
                    .bg(theme.control)
                    .child(
                        div()
                            .h_full()
                            .rounded_full()
                            .bg(theme.accent)
                            .w(relative(done)),
                    )
            } else {
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(button(
                        &theme,
                        "cancel",
                        None,
                        "Cancel",
                        ButtonKind::Plain,
                        cx.listener(|this, _, _, cx| {
                            this.overlay = None;
                            cx.notify();
                        }),
                    ))
                    .child(button(
                        &theme,
                        "unlock",
                        None,
                        "Start Unlock",
                        ButtonKind::Primary,
                        cx.listener(|this, _, _, cx| this.start_unlock(cx)),
                    ))
            })
    }
}

pub fn title(text: &'static str) -> Div {
    div()
        .text_size(px(18.))
        .font_weight(FontWeight::BOLD)
        .child(t(text))
}
