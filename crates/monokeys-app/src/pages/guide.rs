use crate::{
    app::MonoKeys,
    i18n::t,
    icons::{Icon, icon},
    navigation::Navigable,
    theme::Theme,
    widgets::{ButtonKind, button, card, heading, section},
};
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, ElementId, FontWeight, SharedString, Stateful,
    Window, div, prelude::*, px,
};
use monokeys_core::domain::keycode::Keycode;

const EXAMPLE_COLUMNS: u16 = 3;

pub type Steps = [(&'static str, &'static str); 3];

pub fn example(
    theme: &Theme,
    id: impl Into<ElementId>,
    title: &'static str,
    detail: &'static str,
    preview: Option<String>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let theme = *theme;
    div()
        .id(id)
        .min_w_0()
        .p(px(14.))
        .flex()
        .flex_col()
        .justify_between()
        .gap(px(6.))
        .rounded(px(14.))
        .bg(theme.control)
        .border_1()
        .border_color(theme.border)
        .cursor_pointer()
        .hover(move |style| {
            style
                .bg(theme.control_hover)
                .border_color(theme.accent.opacity(0.45))
        })
        .active(|style| style.opacity(0.75))
        .reachable(&theme)
        .on_click(on_click)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(t(title)),
                        )
                        .child(
                            div()
                                .flex_none()
                                .size(px(20.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded_full()
                                .bg(theme.accent.opacity(0.14))
                                .child(icon(Icon::Plus, 11., theme.accent)),
                        ),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .line_height(px(15.5))
                        .text_color(theme.muted)
                        .child(t(detail)),
                ),
        )
        .children(preview.map(|preview| {
            div()
                .mt_1()
                .px_2()
                .py(px(3.))
                .rounded(px(7.))
                .bg(theme.accent.opacity(0.10))
                .text_size(px(11.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.accent)
                .truncate()
                .child(preview)
        }))
}

impl MonoKeys {
    pub fn guided_heading(
        &self,
        title: &'static str,
        detail: impl Into<SharedString>,
        cx: &Context<Self>,
    ) -> Div {
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .child(heading(&self.theme, title, detail))
            .child(button(
                &self.theme,
                "guide",
                Some(if self.guide { Icon::Close } else { Icon::Help }),
                if self.guide {
                    "Close help"
                } else {
                    "How it works"
                },
                ButtonKind::Plain,
                cx.listener(|this, _, _, cx| {
                    this.guide = !this.guide;
                    this.slot = None;
                    cx.notify();
                }),
            ))
    }

    pub fn how_it_works(&self, explanation: &'static str, steps: Steps) -> Div {
        let theme = self.theme;
        let steps = steps
            .into_iter()
            .enumerate()
            .map(|(index, (title, detail))| {
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .gap_2()
                    .child(
                        div()
                            .flex_none()
                            .size(px(22.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .bg(theme.accent.opacity(0.16))
                            .text_color(theme.accent)
                            .text_size(px(12.))
                            .font_weight(FontWeight::BOLD)
                            .child((index + 1).to_string()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(t(title)))
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .line_height(px(15.))
                                    .text_color(theme.muted)
                                    .child(t(detail)),
                            ),
                    )
            });
        card(&theme)
            .flex_none()
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(t(explanation))
            .child(div().flex().gap_4().children(steps))
    }

    pub fn examples(
        &self,
        note: &'static str,
        cards: impl IntoIterator<Item = Stateful<Div>>,
    ) -> AnyElement {
        let theme = self.theme;
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(section(&theme, "Ready-made examples"))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(theme.muted.opacity(0.8))
                            .child(t(note)),
                    ),
            )
            .child(
                div()
                    .grid()
                    .grid_cols(EXAMPLE_COLUMNS)
                    .gap_3()
                    .children(cards),
            )
            .into_any_element()
    }

    pub fn placement(&self, code: Keycode, cx: &Context<Self>) -> Div {
        let theme = self.theme;
        let layers = self
            .editor
            .as_ref()
            .map(|editor| editor.draft().layers_using(code))
            .unwrap_or_default();
        let placed = !layers.is_empty();
        let status = match layers.as_slice() {
            [] => "Not on any key yet".to_owned(),
            [layer] => format!("On a key of layer {layer}"),
            layers => format!("On {} keys", layers.len()),
        };
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(icon(
                Icon::Keyboard,
                17.,
                if placed { theme.success } else { theme.muted },
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_color(if placed { theme.text } else { theme.muted })
                    .child(t(status)),
            )
            .child(button(
                &theme,
                "place",
                Some(Icon::Tap),
                if placed {
                    "Put on another key…"
                } else {
                    "Put on a key…"
                },
                if placed {
                    ButtonKind::Plain
                } else {
                    ButtonKind::Primary
                },
                cx.listener(move |this, _, _, cx| this.start_placing(code, cx)),
            ))
    }

    pub fn clear_button(
        &self,
        clear: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        button(
            &self.theme,
            "clear-entry",
            Some(Icon::Trash),
            "Clear",
            ButtonKind::Danger,
            cx.listener(move |this, _, _, cx| {
                clear(this, cx);
                this.slot = None;
                cx.notify();
            }),
        )
    }

    pub fn fill_free_entry(
        &mut self,
        taken: Vec<bool>,
        fill: impl FnOnce(&mut monokeys_core::domain::snapshot::Snapshot, usize),
        cx: &mut Context<Self>,
    ) {
        let current = (taken.get(self.entry) == Some(&false)).then_some(self.entry);
        let Some(free) = current.or_else(|| taken.iter().position(|taken| !taken)) else {
            self.notify_user("Every slot is in use. Clear one first.", true, cx);
            return;
        };
        if let Some(editor) = self.editor.as_mut() {
            editor.edit(|draft| fill(draft, free));
        }
        self.entry = free;
        self.slot = None;
        self.guide = false;
        cx.notify();
    }
}
