use crate::i18n::t;
use crate::{
    app::{Hold, MonoKeys},
    navigation::Navigable,
    widgets::{chip, tab, text_field},
};
use gpui::{
    AnyElement, Context, FontWeight, KeyDownEvent, SharedString, Window, div, prelude::*, px,
};
use monokeys_core::{
    domain::keycode::{CatalogLimits, Category, Keycode, catalog},
    usecase::editor::Slot,
};
use std::{collections::HashSet, rc::Rc};

const KEY_SPACING: f32 = 6.;
const ROOMY_LAYERS: u8 = 5;
const MODIFIERS: [(u8, &str); 4] = [(1, "⌃"), (4, "⌥"), (2, "⇧"), (8, "⌘")];

pub struct Shelf {
    query: String,
    category: Category,
    limits: CatalogLimits,
    codes: Rc<[(Keycode, SharedString)]>,
    longest: usize,
}

impl MonoKeys {
    fn shelved(
        &self,
        query: &str,
        limits: CatalogLimits,
    ) -> (Rc<[(Keycode, SharedString)]>, usize) {
        let mut shelf = self.shelf.borrow_mut();
        let fresh = shelf.as_ref().is_some_and(|shelf| {
            shelf.query == query && shelf.category == self.category && shelf.limits == limits
        });
        if !fresh {
            let found: Vec<Keycode> = if query.is_empty() {
                catalog(self.category, &limits)
            } else {
                let mut seen = HashSet::new();
                Category::ALL
                    .iter()
                    .flat_map(|category| catalog(*category, &limits))
                    .filter(|code| code.matches(query) && seen.insert(*code))
                    .collect()
            };
            let codes: Rc<[_]> = found
                .into_iter()
                .map(|code| (code, SharedString::from(code.tap_label())))
                .collect();
            let longest = codes
                .iter()
                .map(|(_, label)| label.chars().count())
                .max()
                .unwrap_or(1);
            *shelf = Some(Shelf {
                query: query.to_owned(),
                category: self.category,
                limits,
                codes,
                longest,
            });
        }
        shelf
            .as_ref()
            .map(|shelf| (shelf.codes.clone(), shelf.longest))
            .unwrap_or_default()
    }

    pub fn picker(&self, width: f32, window: &Window, cx: &Context<Self>) -> AnyElement {
        let theme = self.theme;
        let Some(info) = &self.info else {
            return div().into_any_element();
        };
        let query = self.search.trim().to_lowercase();
        let limits = CatalogLimits {
            layers: self.visible_layers(),
            macros: info.macro_count,
            tap_dances: info.tap_dance_count,
        };
        let (codes, longest) = self.shelved(&query, limits);
        let current = self
            .slot
            .and_then(|slot| self.editor.as_ref()?.code_at(slot));
        let enabled = current.is_some();
        let tabs = Category::WITHOUT_OWN_PAGE.iter().map(|category| {
            let category = *category;
            let active = query.is_empty() && category == self.category;
            tab(
                &theme,
                category.title(),
                category.title(),
                active,
                cx.listener(move |this, _, _, cx| {
                    this.category = category;
                    this.search.clear();
                    cx.notify();
                }),
            )
        });
        let cell = match longest {
            0..=6 => 54.,
            7..=8 => 70.,
            _ => 92.,
        };
        let columns = ((width + KEY_SPACING) / (cell + KEY_SPACING)).max(1.) as u16;
        let keys = codes.iter().map(|(code, label)| {
            let (code, label) = (*code, label.clone());
            let active = current == Some(self.combine(code));
            let size = if label.chars().count() > 5 { 10.5 } else { 13. };
            div()
                .id(("code", code.0 as usize))
                .h(px(36.))
                .px_1()
                .overflow_hidden()
                .whitespace_nowrap()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(10.))
                .text_size(px(size))
                .bg(if active { theme.accent } else { theme.control })
                .text_color(if active { theme.on_accent } else { theme.text })
                .when(enabled, |key| {
                    key.cursor_pointer()
                        .hover(move |style| {
                            style.bg(if active {
                                theme.accent
                            } else {
                                theme.control_hover
                            })
                        })
                        .active(|style| style.opacity(0.6))
                        .reachable(&theme)
                        .on_click(cx.listener(move |this, _, _, cx| this.assign(code, cx)))
                })
                .child(label)
        });
        let hint = if !enabled {
            Some("Select a key above, then pick what it does.")
        } else if codes.is_empty() {
            Some("No key with this name. Try “volume”, “arrow” or “M0”.")
        } else {
            Some(self.category.detail()).filter(|detail| query.is_empty() && !detail.is_empty())
        };
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_start()
                    .justify_between()
                    .gap_3()
                    .child(div().flex().flex_wrap().gap_1().children(tabs))
                    .child(
                        text_field(
                            &theme,
                            "search",
                            &self.search_focus,
                            &self.search,
                            t("Search keys"),
                            window,
                            cx.listener(|this, event: &KeyDownEvent, _, cx| {
                                if event.keystroke.key == "enter" {
                                    this.assign_first_match(cx);
                                    cx.stop_propagation();
                                    return;
                                }
                                let focus = this.search_focus.clone();
                                if Self::edit_text(&mut this.search, &focus, event, cx, false) {
                                    cx.stop_propagation();
                                    cx.notify();
                                }
                            }),
                        )
                        .flex_none()
                        .w(px(160.))
                        .h(px(30.))
                        .rounded_full(),
                    ),
            )
            .children(self.hold_bar(current, cx))
            .children(hint.map(|hint| {
                div()
                    .flex_none()
                    .text_size(px(12.))
                    .text_color(theme.muted)
                    .child(t(hint))
            }))
            .child(
                div()
                    .id("codes")
                    .flex_1()
                    .min_h_0()
                    .scrolls_to_focus("codes")
                    .opacity(if enabled { 1. } else { 0.55 })
                    .child(
                        div()
                            .grid()
                            .grid_cols(columns)
                            .gap(px(KEY_SPACING))
                            .pb_16()
                            .children(keys),
                    ),
            )
            .into_any_element()
    }

    fn assign_first_match(&mut self, cx: &mut Context<Self>) {
        let query = self.search.trim().to_lowercase();
        let found = self
            .shelf
            .borrow()
            .as_ref()
            .filter(|shelf| !query.is_empty() && shelf.query == query)
            .and_then(|shelf| Some(shelf.codes.first()?.0));
        if let Some(code) = found {
            self.assign(code, cx);
        }
    }

    fn hold_bar(&self, current: Option<Keycode>, cx: &Context<Self>) -> Option<AnyElement> {
        if matches!(self.slot, None | Some(Slot::Macro { .. })) {
            return None;
        }
        let theme = self.theme;
        let supported = current.is_some_and(|code| matches!(code.0, 0x04..=0xFF | 0x2000..=0x4FFF));
        let layers = self.visible_layers();
        let crowded = layers > ROOMY_LAYERS;
        let mods = match self.hold {
            Hold::Mods(mods) => mods,
            _ => 0,
        };
        let mod_chips = MODIFIERS.map(|(bit, symbol)| {
            chip(
                &theme,
                symbol,
                None,
                symbol,
                mods & bit != 0,
                cx.listener(move |this, _, _, cx| {
                    let next = match this.hold {
                        Hold::Mods(mods) => (mods ^ bit) & 0x0F,
                        _ => bit,
                    };
                    this.set_hold(
                        if next == 0 {
                            Hold::None
                        } else {
                            Hold::Mods(next)
                        },
                        cx,
                    );
                }),
            )
        });
        let layer_chips = (0..layers).map(|layer| {
            let active = self.hold == Hold::Layer(layer);
            chip(
                &theme,
                ("hold-layer", layer as usize),
                None,
                if crowded {
                    format!("L{layer}")
                } else {
                    format!("Layer {layer}")
                },
                active,
                cx.listener(move |this, _, _, cx| {
                    let next = if this.hold == Hold::Layer(layer) {
                        Hold::None
                    } else {
                        Hold::Layer(layer)
                    };
                    this.set_hold(next, cx);
                }),
            )
        });
        Some(
            div()
                .flex()
                .flex_none()
                .flex_wrap()
                .items_center()
                .gap_1()
                .opacity(if supported { 1. } else { 0.5 })
                .child(
                    div()
                        .mr_2()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.muted)
                        .child(t("When held")),
                )
                .child(chip(
                    &theme,
                    "hold-none",
                    None,
                    "Nothing",
                    self.hold == Hold::None,
                    cx.listener(|this, _, _, cx| this.set_hold(Hold::None, cx)),
                ))
                .children(mod_chips)
                .children(layer_chips)
                .into_any_element(),
        )
    }
}
