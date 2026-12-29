use super::{
    Entry,
    guide::{Steps, example},
    page, pane_width, scrolling,
};
use crate::i18n::t;
use crate::{
    app::MonoKeys,
    theme::Theme,
    widgets::{card, stepper},
};
use gpui::{AnyElement, Context, Div, FontWeight, Window, div, prelude::*, px};
use monokeys_core::{
    domain::{keycode::Keycode, recipes, snapshot::TapDance},
    usecase::editor::Slot,
};

const FIELDS: [&str; 4] = ["Tap", "Hold", "Double tap", "Tap, then hold"];
const TERM_STEP: i32 = 10;
const EXPLANATION: &str = "Tap dance gives one key several jobs. The keyboard looks at how you press it: a quick tap, a hold, two taps, or a tap followed by a hold.";
const STEPS: Steps = [
    (
        "Fill the gestures",
        "Only the ones you want. Empty ones do nothing",
    ),
    (
        "Put it on a key",
        "The TD code goes to the key that will do all this",
    ),
    (
        "Apply and try",
        "Too fast or too slow? Change the tapping term",
    ),
];

fn actions(entry: &TapDance) -> [Keycode; 4] {
    [
        entry.on_tap,
        entry.on_hold,
        entry.on_double_tap,
        entry.on_tap_hold,
    ]
}

fn gesture(theme: &Theme, field: usize) -> Div {
    const SHORT: f32 = 9.;
    const LONG: f32 = 34.;
    let presses: &[f32] = match field {
        0 => &[SHORT],
        1 => &[LONG],
        2 => &[SHORT, SHORT],
        _ => &[SHORT, LONG],
    };
    let color = theme.accent;
    div().h(px(9.)).flex().gap(px(5.)).children(
        presses
            .iter()
            .map(move |width| div().w(px(*width)).h_full().rounded_full().bg(color)),
    )
}

impl MonoKeys {
    pub fn tap_dance_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let index = self.entry;
        let entries: Vec<TapDance> = self
            .editor
            .as_ref()
            .map(|editor| editor.draft().tap_dances.clone())
            .unwrap_or_default();
        let term = entries.get(index).map_or(0, |entry| entry.tapping_term);
        let labels: Vec<_> = entries
            .iter()
            .enumerate()
            .map(|(index, entry)| {
                let assigned: Vec<_> = actions(entry)
                    .iter()
                    .filter(|code| !code.is_none())
                    .map(|code| code.description())
                    .collect();
                Entry {
                    title: format!("TD {index}"),
                    summary: (!assigned.is_empty()).then(|| assigned.join(" · ")),
                }
            })
            .collect();
        let wells: Vec<_> = FIELDS
            .iter()
            .enumerate()
            .map(|(field, title)| {
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_2()
                    .child(gesture(&theme, field))
                    .child(self.slot_well(*title, Slot::TapDance { index, field }, cx))
            })
            .collect();
        let step = |delta: i32| {
            move |this: &mut MonoKeys,
                  _: &gpui::ClickEvent,
                  _: &mut Window,
                  cx: &mut Context<MonoKeys>| {
                if let Some(editor) = this.editor.as_mut() {
                    editor.edit(|draft| {
                        let term = &mut draft.tap_dances[index].tapping_term;
                        *term = (i32::from(*term) + delta).clamp(0, 1000) as u16;
                    });
                    cx.notify();
                }
            }
        };
        let empty = labels
            .get(index)
            .is_none_or(|entry: &Entry| entry.summary.is_none());
        let code = Keycode::tap_dance(index as u8);
        let editor = card(&theme)
            .flex_none()
            .flex()
            .flex_col()
            .gap_4()
            .child(div().flex().justify_center().gap_5().children(wells))
            .when(!empty, |card| {
                card.child(div().h(px(1.)).w_full().bg(theme.border))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(t("Tapping term")),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.))
                                            .text_color(theme.muted)
                                            .child(t("Time that separates a tap from a hold")),
                                    ),
                            )
                            .child(stepper(
                                &theme,
                                "term",
                                0,
                                format!("{term} ms"),
                                cx.listener(step(-TERM_STEP)),
                                cx.listener(step(TERM_STEP)),
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(self.placement(code, cx).flex_1())
                            .child(self.clear_button(
                                move |this, _| {
                                    if let Some(editor) = this.editor.as_mut() {
                                        editor.edit(|draft| {
                                            draft.tap_dances[index] = TapDance::default()
                                        });
                                    }
                                },
                                cx,
                            )),
                    )
            });
        let detail = if self.slot.is_some() {
            div()
                .child(editor)
                .child(self.picker(pane_width(window), window, cx))
        } else {
            let cards = recipes::tap_dances()
                .into_iter()
                .enumerate()
                .map(|(id, recipe)| {
                    let content = recipe.content;
                    example(
                        &theme,
                        ("dance-example", id),
                        recipe.title,
                        recipe.detail,
                        None,
                        cx.listener(move |this, _, _, cx| this.add_tap_dance(content, cx)),
                    )
                });
            div().child(
                scrolling("dance-detail")
                    .when(empty || self.guide, |detail| {
                        detail.child(self.how_it_works(EXPLANATION, STEPS))
                    })
                    .child(editor)
                    .child(self.examples("Click one to add it, then change what you want.", cards)),
            )
        };
        page()
            .child(self.guided_heading(
                "Tap Dance",
                "One key, up to four actions, depending on how you press it",
                cx,
            ))
            .child(self.split(labels, "New tap dance", detail, cx))
            .into_any_element()
    }

    pub fn add_tap_dance(&mut self, content: TapDance, cx: &mut Context<Self>) {
        let taken = self
            .editor
            .iter()
            .flat_map(|editor| &editor.draft().tap_dances)
            .map(|entry| !actions(entry).iter().all(|code| code.is_none()))
            .collect();
        self.fill_free_entry(taken, |draft, free| draft.tap_dances[free] = content, cx);
    }
}
