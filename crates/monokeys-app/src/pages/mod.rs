use crate::i18n::t;
mod combos;
mod guide;
mod keys;
mod lighting;
mod macros;
mod settings;
mod tap_dance;

pub use lighting::shade;

use crate::{
    app::MonoKeys,
    icons::Icon,
    navigation::Navigable,
    theme::Theme,
    widgets::{ButtonKind, button},
};
use gpui::{
    AnyElement, Context, Div, FontWeight, SharedString, Stateful, Window, div, prelude::*, px,
};
use monokeys_core::{domain::keycode::Keycode, usecase::editor::Slot};

const LIST_WIDTH: f32 = 216.;
const PAGE_PADDING: f32 = 24.;
const CHROME_WIDTH: f32 = crate::app::SIDEBAR_WIDTH + 2. * PAGE_PADDING + 10.;
const PANE_GAP: f32 = 20.;

pub struct Entry {
    pub title: String,
    pub summary: Option<String>,
}

fn page() -> Div {
    div()
        .size_full()
        .p(px(PAGE_PADDING))
        .flex()
        .flex_col()
        .gap_4()
}

fn full_width(window: &Window) -> f32 {
    f32::from(window.viewport_size().width) - CHROME_WIDTH
}

fn pane_width(window: &Window) -> f32 {
    full_width(window) - LIST_WIDTH - PANE_GAP
}

impl MonoKeys {
    fn split(
        &self,
        entries: Vec<Entry>,
        add: &'static str,
        detail: Div,
        cx: &Context<Self>,
    ) -> Div {
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .gap(px(PANE_GAP))
            .child(self.entry_list(entries, add, cx))
            .child(
                detail
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap_4(),
            )
    }

    fn entry_list(&self, entries: Vec<Entry>, add: &'static str, cx: &Context<Self>) -> AnyElement {
        let theme = self.theme;
        let total = entries.len();
        let used = entries
            .iter()
            .filter(|entry| entry.summary.is_some())
            .count();
        let free = entries.iter().position(|entry| entry.summary.is_none());
        let editing_free = entries
            .get(self.entry)
            .is_some_and(|entry| entry.summary.is_none());
        let current = self.entry;
        let shown = entries
            .into_iter()
            .enumerate()
            .filter(move |(index, entry)| *index == current || entry.summary.is_some());
        let rows = shown.map(|(index, entry)| {
            let active = index == self.entry;
            let used = entry.summary.is_some();
            div()
                .id(("entry", index))
                .flex_none()
                .h(px(46.))
                .px_3()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .rounded(px(12.))
                .cursor_pointer()
                .map(|row| {
                    if active {
                        row.bg(theme.control_hover)
                    } else {
                        row.hover(move |style| style.bg(theme.control))
                    }
                })
                .reachable(&theme)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.entry = index;
                    this.slot = None;
                    cx.notify();
                }))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .line_height(px(17.))
                                .font_weight(if active {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::MEDIUM
                                })
                                .text_color(if active || used {
                                    theme.text
                                } else {
                                    theme.muted
                                })
                                .child(t(entry.title)),
                        )
                        .child(
                            div()
                                .line_height(px(15.))
                                .text_size(px(11.5))
                                .text_color(theme.muted)
                                .truncate()
                                .child(entry.summary.map_or_else(|| t("Empty"), Into::into)),
                        ),
                )
                .when(used, |row| {
                    row.child(
                        div()
                            .flex_none()
                            .size(px(6.))
                            .rounded_full()
                            .bg(theme.accent),
                    )
                })
        });
        div()
            .id("entries")
            .flex_none()
            .w(px(LIST_WIDTH))
            .h_full()
            .scrolls_to_focus("entries")
            .rounded(px(18.))
            .border_1()
            .border_color(theme.border)
            .bg(theme.card)
            .p(px(6.))
            .flex()
            .flex_col()
            .gap(px(2.))
            .children(rows)
            .children(free.filter(|_| !editing_free).map(|free| {
                div().px_1().pt_2().flex_none().child(
                    button(
                        &theme,
                        "new-entry",
                        Some(Icon::Plus),
                        add,
                        ButtonKind::Plain,
                        cx.listener(move |this, _, _, cx| {
                            this.entry = free;
                            this.slot = None;
                            cx.notify();
                        }),
                    )
                    .w_full(),
                )
            }))
            .child(
                div()
                    .flex_none()
                    .p_2()
                    .text_center()
                    .text_size(px(11.5))
                    .text_color(theme.muted)
                    .child(t(format!("{used} of {total} in use"))),
            )
            .into_any_element()
    }

    fn slot_well(
        &self,
        title: impl Into<SharedString>,
        slot: Slot,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let theme = self.theme;
        let code = self
            .editor
            .as_ref()
            .and_then(|editor| editor.code_at(slot))
            .unwrap_or_default();
        let selected = self.slot == Some(slot);
        let title: SharedString = title.into();
        div()
            .id(title.clone())
            .flex()
            .flex_col()
            .items_center()
            .gap_2()
            .cursor_pointer()
            .hover(|style| style.opacity(0.85))
            .rounded(px(15.))
            .reachable(&theme)
            .on_click(cx.listener(move |this, _, _, cx| {
                if this.slot == Some(slot) {
                    this.slot = None;
                    cx.notify();
                } else {
                    this.select(slot, cx);
                }
            }))
            .child(well(&theme, code, selected))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(if selected { theme.text } else { theme.muted })
                    .child(t(title)),
            )
    }
}

fn scrolling(id: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .flex_1()
        .min_h_0()
        .scrolls_to_focus(id)
        .flex()
        .flex_col()
        .gap_4()
        .pb_16()
}

fn well(theme: &Theme, code: Keycode, selected: bool) -> Div {
    let label = if code.is_none() {
        "+".to_string()
    } else {
        code.description()
    };
    let size = if label.chars().count() > 6 { 11. } else { 17. };
    let empty = code.is_none();
    div()
        .min_w(px(72.))
        .h(px(64.))
        .px_3()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(15.))
        .bg(if empty { theme.card } else { theme.key })
        .border_2()
        .when(empty && !selected, |well| well.border_dashed())
        .border_color(if selected { theme.accent } else { theme.border })
        .text_color(if empty { theme.muted } else { theme.text })
        .text_size(px(size))
        .font_weight(FontWeight::MEDIUM)
        .child(label)
}
