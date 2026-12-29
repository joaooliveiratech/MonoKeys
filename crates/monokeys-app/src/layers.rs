use crate::{
    app::{MonoKeys, Overlay},
    i18n::t,
    icons::Icon,
    navigation::Navigable,
    overlays::title,
    screens::{NameLayer, NumberLayers},
    text_input::{self, forget_selection},
    widgets::{ButtonKind, button, chip, icon_button, text_field},
};
use gpui::{
    Context, Div, FontWeight, Hsla, KeyDownEvent, SharedString, Task, Window, div, hsla,
    prelude::*, px,
};
use monokeys_core::{
    domain::snapshot::{LAYER_NAME_LENGTH, LayerLabel, Snapshot, Tint},
    usecase::broadcast::FIRST_WITH_APPS,
};
use std::time::Duration;

const FOLLOW_INTERVAL: Duration = Duration::from_millis(400);
const FOLLOW_REMINDER: usize = 10;

pub fn tint_color(tint: Tint) -> Option<Hsla> {
    let hue = match tint {
        Tint::None => return None,
        Tint::Red => 0.,
        Tint::Orange => 0.075,
        Tint::Yellow => 0.13,
        Tint::Green => 0.38,
        Tint::Blue => 0.58,
        Tint::Purple => 0.77,
    };
    Some(hsla(hue, 0.8, 0.52, 1.))
}

impl MonoKeys {
    pub fn layer_label(&self, layer: u8) -> Option<&LayerLabel> {
        Some(self.editor.as_ref()?.draft().label(layer))
    }

    pub fn layer_title(&self, layer: u8) -> SharedString {
        match self.layer_label(layer) {
            Some(label) if !label.name.trim().is_empty() => label.name.clone().into(),
            _ => t(format!("Layer {layer}")),
        }
    }

    pub fn open_layer(&mut self, layer: u8, cx: &mut Context<Self>) {
        if self.busy || self.overlay.is_some() || layer >= self.visible_layers() {
            return;
        }
        self.layer = layer;
        self.slot = None;
        self.choosing_apps = None;
        forget_selection(&self.layer_focus);
        self.overlay = Some(Overlay::Layer(layer));
        self.refresh_health(cx);
        cx.notify();
    }

    pub fn change_layers(&mut self, change: impl FnOnce(&mut Snapshot), cx: &mut Context<Self>) {
        if let Some(editor) = self.editor.as_mut() {
            editor.edit(change);
            self.keep_labels(cx);
            cx.notify();
        }
    }

    pub fn move_layer(&mut self, from: u8, to: u8, cx: &mut Context<Self>) {
        let movable = 1..self.visible_layers();
        if from == to || !movable.contains(&from) || !movable.contains(&to) {
            return;
        }
        let visible = self.visible_layers();
        self.change_layers(|draft| draft.move_layer(from, to), cx);
        self.show_layer(to, visible);
    }

    pub fn duplicate_layer(&mut self, layer: u8, cx: &mut Context<Self>) {
        let copy = self.visible_layers();
        if self.can_grow() {
            self.change_layers(|draft| draft.copy_layer(layer, copy), cx);
            self.show_layer(copy, copy + 1);
        }
    }

    fn show_layer(&mut self, layer: u8, visible: u8) {
        self.opened_layers = visible;
        self.layer = layer;
        self.slot = None;
        forget_selection(&self.layer_focus);
        if let Some(Overlay::Layer(shown)) = self.overlay.as_mut() {
            *shown = layer;
        }
    }

    pub fn can_grow(&self) -> bool {
        self.info
            .as_ref()
            .is_some_and(|info| self.visible_layers() < info.layers)
    }

    pub fn keep_labels(&mut self, cx: &mut Context<Self>) {
        let (Some(info), Some(editor)) = (&self.info, self.editor.as_mut()) else {
            return;
        };
        let uid = info.uid;
        if editor.settle_labels() {
            let labels = editor.device().labels.clone();
            if self.labels.get(&uid) != Some(&labels) {
                self.labels.insert(uid, labels);
                self.save_preferences(cx);
            }
        }
        self.show_names_on_screens(cx);
    }

    pub fn follow_names(&mut self, cx: &mut Context<Self>) {
        let (Some(info), Some(editor)) = (&self.info, self.editor.as_mut()) else {
            return;
        };
        let screens = self.screens.read(cx);
        if screens.loading {
            return;
        }
        if !self.labels.contains_key(&info.uid) {
            let names = screens.project.layer_names.clone();
            editor.edit_without_history(|draft| {
                for (layer, name) in (0..).zip(names).take(draft.layers.len()) {
                    draft.edit_label(layer, |label| label.name = name);
                }
            });
            self.keep_labels(cx);
        } else {
            self.show_names_on_screens(cx);
        }
    }

    fn show_names_on_screens(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = &self.editor else {
            return;
        };
        let names: Vec<String> = (0..self.screens.read(cx).project.layer_names.len())
            .map(|layer| editor.draft().label(layer as u8).name.clone())
            .collect();
        self.screens
            .update(cx, |screens, cx| screens.show_layer_names(names, cx));
    }

    pub fn name_layer(&mut self, asked: &NameLayer, cx: &mut Context<Self>) {
        let NameLayer { layer, name } = asked;
        self.change_layers(
            |draft| draft.edit_label(*layer, |label| label.name.clone_from(name)),
            cx,
        );
    }

    pub fn number_layers(&mut self, asked: &NumberLayers, cx: &mut Context<Self>) {
        let clears = asked.clears;
        self.change_layers(
            |draft| {
                for layer in 0..draft.layers.len() as u8 {
                    draft.edit_label(layer, |label| {
                        label.name = if clears {
                            String::new()
                        } else {
                            format!("L{layer}")
                        }
                    });
                }
            },
            cx,
        );
    }

    pub fn follow_apps(cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            let (mut last, mut rounds) = (0, 0);
            loop {
                let Ok(wanted) = this.read_with(cx, |this, _| this.layer_of_front_app()) else {
                    return;
                };
                if let Some(layer) = wanted {
                    rounds += 1;
                    if layer != last || layer != 0 && rounds >= FOLLOW_REMINDER {
                        let Ok(session) = this.read_with(cx, |this, _| this.session.clone()) else {
                            return;
                        };
                        let sent = cx
                            .background_executor()
                            .spawn(async move {
                                crate::app::with_session(&session, |session| {
                                    session.follow_layer(layer)
                                })
                            })
                            .await;
                        if sent.is_ok() {
                            (last, rounds) = (layer, 0);
                        }
                    }
                } else if last != 0 {
                    last = u8::MAX;
                }
                cx.background_executor().timer(FOLLOW_INTERVAL).await;
            }
        })
    }

    fn layer_of_front_app(&self) -> Option<u8> {
        let device = self.editor.as_ref()?.device();
        if self.busy || !self.is_ready() || self.unlock_is_running() {
            return None;
        }
        if device.labels.iter().all(|label| label.apps.is_empty()) {
            return Some(0);
        }
        let front = (self.apps.front)()?;
        Some(device.layer_for_app(&front.id))
    }

    pub fn layer_panel(&self, layer: u8, window: &Window, cx: &Context<Self>) -> Div {
        let theme = self.theme;
        let label = self.layer_label(layer).cloned().unwrap_or_default();
        let last = self.visible_layers().saturating_sub(1);
        let tints = Tint::ALL.map(|tint| {
            let color = tint_color(tint);
            div()
                .id(("tint", tint as usize))
                .size(px(26.))
                .rounded_full()
                .cursor_pointer()
                .border_2()
                .border_color(if label.tint == tint {
                    theme.text
                } else {
                    theme.border
                })
                .bg(color.unwrap_or(theme.control))
                .reachable(&theme)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.change_layers(
                        |draft| draft.edit_label(layer, |label| label.tint = tint),
                        cx,
                    )
                }))
        });
        let shift = |id: &'static str, text: &'static str, to: u8| {
            button(
                &theme,
                id,
                None,
                text,
                ButtonKind::Plain,
                cx.listener(move |this, _, _, cx| this.move_layer(layer, to, cx)),
            )
        };
        div()
            .w(px(500.))
            .child(title("Edit layer"))
            .child(
                div()
                    .text_color(theme.muted)
                    .child(t(format!("Layer {layer}"))),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_4()
                    .child(
                        text_field(
                            &theme,
                            "layer-name-field",
                            &self.layer_focus,
                            &label.name,
                            t("Name, up to 12 letters"),
                            window,
                            cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                                this.type_layer_name(layer, event, cx)
                            }),
                        )
                        .flex_1(),
                    )
                    .child(div().flex().gap(px(6.)).children(tints)),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .when(layer > 1, |row| {
                        row.child(shift("move-left", "Move left", layer - 1))
                    })
                    .when(layer > 0 && layer < last, |row| {
                        row.child(shift("move-right", "Move right", layer + 1))
                    })
                    .when(self.can_grow(), |row| {
                        row.child(button(
                            &theme,
                            "duplicate-layer",
                            Some(Icon::Copy),
                            "Duplicate",
                            ButtonKind::Plain,
                            cx.listener(move |this, _, _, cx| this.duplicate_layer(layer, cx)),
                        ))
                    })
                    .when(self.can_remove_layer(layer), |row| {
                        row.child(button(
                            &theme,
                            "remove-this-layer",
                            Some(Icon::Trash),
                            "Remove",
                            ButtonKind::Danger,
                            cx.listener(move |this, _, _, cx| {
                                this.overlay = None;
                                this.remove_layer(layer, cx);
                            }),
                        ))
                    }),
            )
            .when(layer > 0, |panel| {
                panel.child(self.layer_apps(layer, &label, cx))
            })
            .child(div().flex().justify_end().child(button(
                &theme,
                "close-layer",
                None,
                "Done",
                ButtonKind::Primary,
                cx.listener(|this, _, _, cx| {
                    this.overlay = None;
                    cx.notify();
                }),
            )))
    }

    fn type_layer_name(&mut self, layer: u8, event: &KeyDownEvent, cx: &mut Context<Self>) {
        if event.keystroke.key == "enter" {
            self.overlay = None;
            cx.stop_propagation();
            cx.notify();
            return;
        }
        let Some(before) = self.layer_label(layer).map(|label| label.name.clone()) else {
            return;
        };
        let mut name = before.clone();
        if !text_input::edit_text(&mut name, &self.layer_focus.clone(), event, cx, false) {
            return;
        }
        cx.stop_propagation();
        if name != before && name.chars().count() <= LAYER_NAME_LENGTH.max(before.chars().count()) {
            self.name_layer(&NameLayer { layer, name }, cx);
        }
        cx.notify();
    }

    fn layer_apps(&self, layer: u8, label: &LayerLabel, cx: &Context<Self>) -> Div {
        let theme = self.theme;
        let chosen = label.apps.iter().enumerate().map(|(index, app)| {
            let id = app.id.clone();
            div()
                .flex()
                .items_center()
                .gap_1()
                .pl_3()
                .pr_1()
                .h(px(30.))
                .rounded_full()
                .bg(theme.control)
                .child(app.name.clone())
                .child(icon_button(
                    &theme,
                    ("forget-app", index),
                    Icon::Close,
                    theme.muted,
                    cx.listener(move |this, _, _, cx| {
                        let id = id.clone();
                        this.change_layers(
                            |draft| {
                                draft.edit_label(layer, |label| {
                                    label.apps.retain(|app| app.id != id)
                                })
                            },
                            cx,
                        )
                    }),
                ))
        });
        let choices = self.choosing_apps.iter().flatten().enumerate();
        let choices = choices
            .filter(|(_, app)| label.apps.iter().all(|known| known.id != app.id))
            .map(|(index, app)| {
                let app = app.clone();
                div()
                    .id(("app", index))
                    .px_3()
                    .py(px(5.))
                    .rounded(px(8.))
                    .cursor_pointer()
                    .hover(|style| style.bg(theme.control_hover))
                    .reachable(&theme)
                    .child(app.name.clone())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let app = app.clone();
                        this.choosing_apps = None;
                        this.change_layers(|draft| draft.follow_app(layer, app), cx)
                    }))
            });
        let versions = self.health.iter().flat_map(|health| health.screens);
        let outdated = self.health.is_some()
            && !versions
                .flatten()
                .any(|status| status.version >= FIRST_WITH_APPS);
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .child(t("Turn on with an app")),
            )
            .child(div().text_size(px(12.)).text_color(theme.muted).child(t(
                "This layer is on while one of these apps is in front and MonoKeys is open.",
            )))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .children(chosen)
                    .child(chip(
                        &theme,
                        "choose-app",
                        Some(Icon::Plus),
                        "Add an open app",
                        self.choosing_apps.is_some(),
                        cx.listener(|this, _, _, cx| {
                            this.choosing_apps = match this.choosing_apps {
                                Some(_) => None,
                                None => Some((this.apps.running)()),
                            };
                            cx.notify();
                        }),
                    )),
            )
            .when(self.choosing_apps.is_some(), |tool| {
                tool.child(
                    div()
                        .id("open-apps")
                        .max_h(px(170.))
                        .scrolls_to_focus("open-apps")
                        .p_1()
                        .rounded(px(12.))
                        .bg(theme.card)
                        .children(choices),
                )
            })
            .when(outdated && !label.apps.is_empty(), |tool| {
                tool.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(
                            div()
                                .text_color(theme.changed)
                                .child(t("This needs the newest MonoKeys firmware.")),
                        )
                        .child(button(
                            &theme,
                            "firmware-for-apps",
                            None,
                            "Install Firmware…",
                            ButtonKind::Plain,
                            cx.listener(|this, _, _, cx| this.open_installer(cx)),
                        )),
                )
            })
    }
}
