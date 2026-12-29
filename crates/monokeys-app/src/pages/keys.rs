use super::{full_width, page};
use crate::i18n::t;
use crate::{
    app::{MAX_LAYERS, MonoKeys, Overlay},
    icons::{Icon, icon},
    keyboard_view::unit_for,
    layers::tint_color,
    navigation::Navigable,
    saved::SavedKind,
    theme::SPRING,
    widgets::{ButtonKind, button, card, icon_button},
};
use gpui::{
    AnimationExt, AnyElement, ClickEvent, Context, FontWeight, KeyDownEvent, SpringAnimation,
    Window, div, prelude::*, px,
};
use monokeys_core::domain::{keycode::Keycode, snapshot::Tint};

const LAYER_TAB_WIDTH: f32 = 84.;
const REMOVE_SIZE: f32 = 17.;
const NARROW_TAB_WIDTH: f32 = 36.;
const ROOMY_LAYERS: u8 = 6;
const RESERVED_WIDTH: f32 = 300.;

impl MonoKeys {
    pub fn keys_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let shape = self.info.as_ref().map_or((16., 6.), |info| {
            (info.definition.width, info.definition.height)
        });
        let viewport = window.viewport_size();
        let unit = unit_for(viewport.width - px(RESERVED_WIDTH), viewport.height, shape);
        let theme = self.theme;
        page()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_y_2()
                    .items_center()
                    .justify_between()
                    .child(self.layer_tabs(cx))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(button(
                                &theme,
                                "heatmap",
                                Some(Icon::Lighting),
                                if self.heatmap {
                                    "Heatmap ✓"
                                } else {
                                    "Heatmap"
                                },
                                if self.heatmap {
                                    ButtonKind::Primary
                                } else {
                                    ButtonKind::Plain
                                },
                                cx.listener(|this, _, _, cx| {
                                    this.heatmap = !this.heatmap;
                                    cx.notify();
                                }),
                            ))
                            .child(button(
                                &theme,
                                "profiles",
                                Some(Icon::Library),
                                "Profiles…",
                                ButtonKind::Plain,
                                cx.listener(|this, _, _, cx| {
                                    this.open_saved(SavedKind::Profiles, cx)
                                }),
                            ))
                            .child(button(
                                &theme,
                                "sheet",
                                Some(Icon::Export),
                                "PDF or PNG…",
                                ButtonKind::Plain,
                                cx.listener(|this, _, _, cx| {
                                    this.overlay = Some(Overlay::Sheet);
                                    cx.notify();
                                }),
                            )),
                    ),
            )
            .when(self.heatmap, |page| {
                page.child(
                    card(&theme)
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_4()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_4()
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(t("Typing Heatmap & Statistics")),
                                )
                                .child(div().text_size(px(12.5)).text_color(theme.muted).child(
                                    format!(
                                        "{} {} · {} {}",
                                        self.stats.total_presses,
                                        t("total presses"),
                                        self.stats.key_counts.len(),
                                        t("unique keys")
                                    ),
                                )),
                        )
                        .child(button(
                            &theme,
                            "reset-stats",
                            Some(Icon::Trash),
                            "Reset",
                            ButtonKind::Plain,
                            cx.listener(|this, _, _, cx| {
                                this.stats.reset();
                                this.stats_store.save(&this.stats);
                                cx.notify();
                            }),
                        )),
                )
            })
            .child(
                div()
                    .flex()
                    .justify_center()
                    .py_2()
                    .child(self.keyboard(unit, cx)),
            )
            .child(match self.placing {
                Some(code) => self.placing_banner(code, cx),
                None => self.picker(full_width(window), window, cx),
            })
            .into_any_element()
    }

    fn placing_banner(&self, code: Keycode, cx: &Context<Self>) -> AnyElement {
        let theme = self.theme;
        card(&theme)
            .flex_none()
            .flex()
            .items_center()
            .gap_4()
            .border_color(theme.accent)
            .child(icon(Icon::Tap, 24., theme.accent))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t(format!(
                                "Click the key that will run {}",
                                code.tap_label()
                            ))),
                    )
                    .child(
                        div()
                            .text_color(theme.muted)
                            .child(t("Change the layer above to use a key of another layer.")),
                    ),
            )
            .child(button(
                &theme,
                "cancel-placing",
                None,
                "Cancel",
                ButtonKind::Plain,
                cx.listener(|this, _, _, cx| {
                    this.placing = None;
                    cx.notify();
                }),
            ))
            .into_any_element()
    }

    fn layer_tabs(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let layers = self.visible_layers();
        let crowded = layers > ROOMY_LAYERS;
        let width = if crowded {
            NARROW_TAB_WIDTH
        } else {
            LAYER_TAB_WIDTH
        };
        let can_grow = layers > 0 && layers < MAX_LAYERS;
        let tabs = (0..layers).map(|layer| {
            let active = layer == self.layer;
            div()
                .id(("layer", layer as usize))
                .group(format!("layer-{layer}"))
                .relative()
                .w(px(width))
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .font_weight(if active {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .text_color(if active { theme.text } else { theme.muted })
                .rounded_full()
                .reachable(&theme)
                .gap(px(5.))
                .px(px(if crowded { 2. } else { 8. }))
                .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                    if event.click_count() == 2 {
                        this.open_layer(layer, cx);
                        return;
                    }
                    this.layer = layer;
                    this.slot = None;
                    cx.notify();
                }))
                .children(
                    tint_color(
                        self.layer_label(layer)
                            .map_or(Tint::None, |label| label.tint),
                    )
                    .map(|color| div().flex_none().size(px(7.)).rounded_full().bg(color)),
                )
                .child(div().min_w_0().truncate().child(if crowded {
                    layer.to_string().into()
                } else {
                    self.layer_title(layer)
                }))
                .when(self.can_remove_layer(layer), |tab| {
                    tab.on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                        if matches!(event.keystroke.key.as_str(), "backspace" | "delete") {
                            cx.stop_propagation();
                            this.remove_layer(layer, cx);
                        }
                    }))
                    .child(
                        div()
                            .id(("remove-layer", layer as usize))
                            .absolute()
                            .top(px(-3.))
                            .right(px(0.))
                            .size(px(REMOVE_SIZE))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .bg(theme.elevated)
                            .border_1()
                            .border_color(theme.border)
                            .invisible()
                            .group_hover(format!("layer-{layer}"), |style| style.visible())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.remove_layer(layer, cx);
                            }))
                            .child(icon(Icon::Close, 10., theme.danger)),
                    )
                })
        });
        let strip = div()
            .relative()
            .flex()
            .h(px(36.))
            .p(px(3.))
            .rounded_full()
            .bg(theme.control)
            .child(
                div()
                    .absolute()
                    .top(px(3.))
                    .left(px(3.))
                    .w(px(width))
                    .h(px(30.))
                    .rounded_full()
                    .bg(theme.segment)
                    .shadow_sm()
                    .with_spring(
                        "layer-highlight",
                        SpringAnimation::new(SPRING).to(px(3. + f32::from(self.layer) * width)),
                        |pill, left| pill.left(left),
                    ),
            )
            .children(tabs);
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(strip)
            .child(icon_button(
                &theme,
                "edit-layer",
                Icon::Pencil,
                theme.text,
                cx.listener(|this, _, _, cx| this.open_layer(this.layer, cx)),
            ))
            .when(can_grow, |row| {
                row.child(button(
                    &theme,
                    "add-layer",
                    Some(Icon::Plus),
                    "Add layer",
                    ButtonKind::Plain,
                    cx.listener(|this, _, _, cx| this.add_layer(cx)),
                ))
            })
            .into_any_element()
    }
}
