use super::{
    Entry,
    guide::{Steps, example},
    page, pane_width, scrolling,
};
use crate::i18n::t;
use crate::{
    app::MonoKeys,
    icons::{Icon, icon},
    text_input::{forget_selection, insert_text},
    widgets::{ButtonKind, button, card, chip, icon_button, section, stepper, text_field},
};
use gpui::{AnyElement, Context, KeyDownEvent, Window, div, prelude::*, px};
use monokeys_core::{
    domain::{
        keycode::Keycode,
        macros::{Macro, MacroAction, encoded_size},
        recipes,
    },
    usecase::editor::Slot,
};

const DELAY_STEP: i32 = 50;
const MAX_DELAY: i32 = 60_000;
const EXPLANATION: &str = "A macro is a recording: one key press plays the whole sequence, like typing your email or running a shortcut with several steps.";
const STEPS: Steps = [
    (
        "Build the sequence",
        "Use an example or add the steps in order",
    ),
    (
        "Put it on a key",
        "The macro only runs when a key has its code",
    ),
    (
        "Apply",
        "The keyboard asks you to hold four keys, for safety",
    ),
];

fn describe(action: &MacroAction) -> String {
    match action {
        MacroAction::Text(text) if text.is_empty() => "Type…".into(),
        MacroAction::Text(text) => format!("Type “{}”", text.replace('\n', "⏎")),
        MacroAction::Tap(code) => format!("Tap {}", name(*code)),
        MacroAction::Down(code) => format!("Press {}", name(*code)),
        MacroAction::Up(code) => format!("Release {}", name(*code)),
        MacroAction::Delay(ms) => format!("Wait {ms} ms"),
        MacroAction::Raw(_) => "Unknown step".into(),
    }
}

fn glyph(action: &MacroAction) -> Option<Icon> {
    match action {
        MacroAction::Text(_) => Some(Icon::Text),
        MacroAction::Tap(_) => Some(Icon::Tap),
        MacroAction::Down(_) => Some(Icon::Down),
        MacroAction::Up(_) => Some(Icon::Up),
        MacroAction::Delay(_) => Some(Icon::Clock),
        MacroAction::Raw(_) => None,
    }
}

fn name(code: Keycode) -> String {
    if code.is_none() {
        "…".into()
    } else {
        code.description()
    }
}

impl MonoKeys {
    pub fn macros_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let index = self.entry;
        let macros = self
            .editor
            .as_ref()
            .map_or(&[][..], |editor| &editor.draft().macros);
        let capacity = self.info.as_ref().map_or(0, |info| info.macro_capacity);
        let usage = match encoded_size(macros) {
            Ok(size) if size * 10 > usize::from(capacity) * 8 => {
                format!("{size} of {capacity} bytes used")
            }
            Ok(_) => "One key plays a whole sequence".into(),
            Err(error) => error.to_string(),
        };
        let entries = macros
            .iter()
            .enumerate()
            .map(|(index, steps)| {
                let described: Vec<_> = steps.iter().map(|step| t(describe(step))).collect();
                Entry {
                    title: format!("M{index}"),
                    summary: (!steps.is_empty()).then(|| described.join(", ")),
                }
            })
            .collect();
        let steps = macros.get(index).cloned().unwrap_or_default();
        let selected = match self.slot {
            Some(Slot::Macro { step, .. }) => steps.get(step).cloned().map(|action| (step, action)),
            _ => None,
        };
        let step_chips = steps.iter().enumerate().map(|(step, action)| {
            let slot = Slot::Macro { index, step };
            let selected = self.slot == Some(slot);
            let step_chip = chip(
                &theme,
                ("step", step),
                glyph(action),
                describe(action),
                selected,
                cx.listener(move |this, _, window, cx| {
                    if selected {
                        this.slot = None;
                        cx.notify();
                    } else {
                        this.select(slot, cx);
                        forget_selection(&this.text_focus);
                        window.focus(&this.text_focus, cx);
                    }
                }),
            );
            div()
                .flex()
                .items_center()
                .gap_2()
                .when(step > 0, |row| {
                    row.child(icon(Icon::Arrow, 12., theme.muted))
                })
                .child(step_chip)
        });
        let additions = [
            ("Type text", MacroAction::Text(String::new())),
            ("Tap a key", MacroAction::Tap(Keycode::NONE)),
            ("Hold a key", MacroAction::Down(Keycode::NONE)),
            ("Release a key", MacroAction::Up(Keycode::NONE)),
            ("Wait", MacroAction::Delay(100)),
        ]
        .map(|(label, action)| {
            button(
                &theme,
                label,
                Some(Icon::Plus),
                label,
                ButtonKind::Plain,
                cx.listener(move |this, _, window, cx| {
                    if let Some(editor) = this.editor.as_mut() {
                        editor.edit(|draft| draft.macros[index].push(action.clone()));
                        let step = editor.draft().macros[index].len() - 1;
                        this.select(Slot::Macro { index, step }, cx);
                        forget_selection(&this.text_focus);
                        window.focus(&this.text_focus, cx);
                    }
                }),
            )
        });
        let picks_key = matches!(
            selected,
            Some((
                _,
                MacroAction::Tap(_) | MacroAction::Down(_) | MacroAction::Up(_)
            ))
        );
        let empty = steps.is_empty();
        let editing = selected.is_some();
        let builder = card(&theme)
            .flex_none()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .min_h(px(30.))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .children(step_chips)
                    .when(empty, |list| {
                        list.child(div().text_color(theme.muted).child(t(
                            "No steps yet. Add the first one or start from an example.",
                        )))
                    }),
            )
            .children(
                selected.map(|(step, action)| self.step_editor(index, step, action, window, cx)),
            )
            .child(div().h(px(1.)).w_full().bg(theme.border))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(section(&theme, "Add a step"))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .children(additions),
                    ),
            )
            .when(!empty && !editing, |card| {
                card.child(div().h(px(1.)).w_full().bg(theme.border)).child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            self.placement(Keycode::macro_slot(index as u8), cx)
                                .flex_1(),
                        )
                        .child(self.clear_button(
                            move |this, _| {
                                if let Some(editor) = this.editor.as_mut() {
                                    editor.edit(|draft| draft.macros[index].clear());
                                }
                            },
                            cx,
                        )),
                )
            });
        let detail = if picks_key {
            div()
                .child(builder)
                .child(self.picker(pane_width(window), window, cx))
        } else {
            let cards = recipes::macros()
                .into_iter()
                .enumerate()
                .map(|(id, recipe)| {
                    let preview: Vec<_> = recipe
                        .content
                        .iter()
                        .map(|step| t(describe(step)))
                        .collect();
                    let content = recipe.content;
                    example(
                        &theme,
                        ("macro-example", id),
                        recipe.title,
                        recipe.detail,
                        Some(preview.join(" · ")),
                        cx.listener(move |this, _, _, cx| this.add_macro(content.clone(), cx)),
                    )
                });
            div().child(
                scrolling("macro-detail")
                    .when(empty || self.guide, |detail| {
                        detail.child(self.how_it_works(EXPLANATION, STEPS))
                    })
                    .child(builder)
                    .when(!editing, |detail| {
                        detail.child(
                            self.examples("Click one to add it, then change what you want.", cards),
                        )
                    }),
            )
        };
        page()
            .child(self.guided_heading("Macros", usage, cx))
            .child(self.split(entries, "New macro", detail, cx))
            .into_any_element()
    }

    pub fn add_macro(&mut self, content: Macro, cx: &mut Context<Self>) {
        let taken = self
            .editor
            .iter()
            .flat_map(|editor| &editor.draft().macros)
            .map(|steps| !steps.is_empty())
            .collect();
        self.fill_free_entry(taken, |draft, free| draft.macros[free] = content, cx);
    }

    pub fn move_step(&mut self, index: usize, step: usize, forward: bool, cx: &mut Context<Self>) {
        let Some(editor) = self.editor.as_mut() else {
            return;
        };
        let target = if forward {
            step + 1
        } else {
            step.wrapping_sub(1)
        };
        if target < editor.draft().macros[index].len() {
            editor.edit(|draft| draft.macros[index].swap(step, target));
            self.select(
                Slot::Macro {
                    index,
                    step: target,
                },
                cx,
            );
        }
    }

    fn step_editor(
        &self,
        index: usize,
        step: usize,
        action: MacroAction,
        window: &Window,
        cx: &Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let editor = match action {
            MacroAction::Text(text) => text_field(
                &theme,
                "macro-text",
                &self.text_focus,
                &text,
                "",
                window,
                cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                    let focus = this.text_focus.clone();
                    let Some(editor) = this.editor.as_mut() else {
                        return;
                    };
                    let mut typed = false;
                    editor.edit(|draft| {
                        if let Some(MacroAction::Text(text)) = draft.macros[index].get_mut(step) {
                            typed = if event.keystroke.key == "enter" {
                                insert_text(text, &focus, "\n");
                                true
                            } else {
                                MonoKeys::edit_text(text, &focus, event, cx, true)
                            };
                        }
                    });
                    if typed {
                        cx.stop_propagation();
                        cx.notify();
                    }
                }),
            )
            .flex_1()
            .min_h(px(34.))
            .into_any_element(),
            MacroAction::Delay(ms) => {
                let change = |delta: i32| {
                    cx.listener(move |this: &mut MonoKeys, _: &gpui::ClickEvent, _, cx| {
                        if let Some(editor) = this.editor.as_mut() {
                            editor.edit(|draft| {
                                if let Some(MacroAction::Delay(ms)) =
                                    draft.macros[index].get_mut(step)
                                {
                                    *ms = (i32::from(*ms) + delta).clamp(DELAY_STEP, MAX_DELAY)
                                        as u16;
                                }
                            });
                            cx.notify();
                        }
                    })
                };
                div()
                    .flex_1()
                    .flex()
                    .child(stepper(
                        &theme,
                        "delay",
                        step,
                        format!("{ms} ms"),
                        change(-DELAY_STEP),
                        change(DELAY_STEP),
                    ))
                    .into_any_element()
            }
            _ => div()
                .flex_1()
                .text_color(theme.muted)
                .child(t("Pick the key for this step below."))
                .into_any_element(),
        };
        div()
            .flex()
            .items_center()
            .gap_3()
            .child(editor)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .child(icon_button(
                        &theme,
                        "step-back",
                        Icon::Back,
                        theme.muted,
                        cx.listener(move |this, _, _, cx| this.move_step(index, step, false, cx)),
                    ))
                    .child(icon_button(
                        &theme,
                        "step-forward",
                        Icon::Arrow,
                        theme.muted,
                        cx.listener(move |this, _, _, cx| this.move_step(index, step, true, cx)),
                    )),
            )
            .child(button(
                &theme,
                "remove-step",
                Some(Icon::Trash),
                "Remove Step",
                ButtonKind::Danger,
                cx.listener(move |this, _, _, cx| {
                    if let Some(editor) = this.editor.as_mut() {
                        editor.edit(|draft| {
                            draft.macros[index].remove(step);
                        });
                    }
                    this.slot = None;
                    cx.notify();
                }),
            ))
            .into_any_element()
    }
}
