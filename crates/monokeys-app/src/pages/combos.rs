use super::{
    Entry,
    guide::{Steps, example},
    page, pane_width, scrolling,
};
use crate::{
    app::MonoKeys,
    i18n::t,
    icons::{Icon, icon},
    widgets::card,
};
use gpui::{AnyElement, Context, Window, div, prelude::*, px};
use monokeys_core::{
    domain::{recipes, snapshot::Combo},
    usecase::editor::Slot,
};

const INPUTS: [&str; 4] = ["Key 1", "Key 2", "Key 3", "Key 4"];
const EXPLANATION: &str = "A combo is a shortcut made of neighbor keys. Pressed one by one they type normally; pressed together they send something else.";
const STEPS: Steps = [
    (
        "Choose the keys",
        "From two to four, easy to press at the same time",
    ),
    (
        "Choose what it sends",
        "A key, a shortcut like ⌘C or even a macro",
    ),
    (
        "Press together",
        "Almost at the same time. The limit is in Settings",
    ),
];

fn summary(combo: &Combo) -> Option<String> {
    if *combo == Combo::default() {
        return None;
    }
    let inputs: Vec<_> = combo
        .inputs
        .iter()
        .filter(|code| !code.is_none())
        .map(|code| code.tap_label())
        .collect();
    Some(format!(
        "{} → {}",
        inputs.join(" + "),
        combo.output.description()
    ))
}

impl MonoKeys {
    pub fn combos_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let entries = self
            .editor
            .iter()
            .flat_map(|editor| &editor.draft().combos)
            .enumerate()
            .map(|(index, combo)| Entry {
                title: format!("Combo {}", index + 1),
                summary: summary(combo),
            })
            .collect();
        let index = self.entry;
        let inputs: Vec<_> = INPUTS
            .iter()
            .enumerate()
            .map(|(field, title)| self.slot_well(*title, Slot::Combo { index, field }, cx))
            .collect();
        let combo = self
            .editor
            .as_ref()
            .and_then(|editor| editor.draft().combos.get(index).copied())
            .unwrap_or_default();
        let empty = combo == Combo::default();
        let choosing = self.slot.is_some();
        let status = self.combo_problem(&combo);
        let editor = card(&theme)
            .flex_none()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .justify_center()
                    .gap_4()
                    .children(inputs)
                    .child(div().h(px(64.)).flex().items_center().child(icon(
                        Icon::Arrow,
                        22.,
                        theme.muted,
                    )))
                    .child(self.slot_well("Sends", Slot::Combo { index, field: 4 }, cx)),
            )
            .when(!empty, |card| {
                card.child(div().h(px(1.)).w_full().bg(theme.border)).child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(match status {
                            Some(problem) => div().text_color(theme.changed).child(t(problem)),
                            None => div()
                                .text_color(theme.muted)
                                .child(t("Ready. Apply, then press the keys together.")),
                        })
                        .child(self.clear_button(
                            move |this, _| {
                                if let Some(editor) = this.editor.as_mut() {
                                    editor.edit(|draft| draft.combos[index] = Combo::default());
                                }
                            },
                            cx,
                        )),
                )
            });
        let detail = if choosing {
            div()
                .child(editor)
                .child(self.picker(pane_width(window), window, cx))
        } else {
            let cards = recipes::combos()
                .into_iter()
                .enumerate()
                .map(|(id, recipe)| {
                    let content = recipe.content;
                    example(
                        &theme,
                        ("combo-example", id),
                        recipe.title,
                        recipe.detail,
                        summary(&content),
                        cx.listener(move |this, _, _, cx| this.add_combo(content, cx)),
                    )
                });
            div().child(
                scrolling("combo-detail")
                    .when(empty || self.guide, |detail| {
                        detail.child(self.how_it_works(EXPLANATION, STEPS))
                    })
                    .child(editor)
                    .child(self.examples("Click one to add it, then change what you want.", cards)),
            )
        };
        page()
            .child(self.guided_heading("Combos", "Press keys together to send another one", cx))
            .child(self.split(entries, "New combo", detail, cx))
            .into_any_element()
    }

    pub fn add_combo(&mut self, content: Combo, cx: &mut Context<Self>) {
        let taken = self
            .editor
            .iter()
            .flat_map(|editor| &editor.draft().combos)
            .map(|combo| *combo != Combo::default())
            .collect();
        self.fill_free_entry(taken, |draft, free| draft.combos[free] = content, cx);
    }

    fn combo_problem(&self, combo: &Combo) -> Option<String> {
        let keys: Vec<_> = combo.inputs.iter().filter(|code| !code.is_none()).collect();
        if keys.len() < 2 {
            return Some("Choose at least two keys to press.".into());
        }
        if combo.output.is_none() {
            return Some("Choose what the combo sends.".into());
        }
        let draft = self.editor.as_ref()?.draft();
        let missing = keys
            .into_iter()
            .find(|code| draft.layers_using(**code).is_empty())?;
        Some(format!(
            "No key sends {}, so this combo never runs.",
            missing.description()
        ))
    }
}
