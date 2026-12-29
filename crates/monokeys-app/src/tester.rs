use crate::{
    app::{MonoKeys, Overlay, UNLOCK_STEPS, UnlockReason, with_session},
    i18n::t,
    overlays::title,
    widgets::{ButtonKind, button},
};
use gpui::{Context, Div, FontWeight, Task, div, prelude::*, px};
use monokeys_core::{
    domain::layout::Control,
    usecase::session::{Session, SessionError},
};
use std::{collections::BTreeSet, time::Duration};

const POLL: Duration = Duration::from_millis(25);
const UNIT: f32 = 44.;

#[derive(Default)]
pub struct Tester {
    pub held: Vec<(u8, u8)>,
    pub seen: BTreeSet<(u8, u8)>,
    task: Option<Task<()>>,
}

impl MonoKeys {
    pub fn open_tester(&mut self, cx: &mut Context<Self>) {
        if self.busy || self.overlay.is_some() || !self.is_ready() {
            return;
        }
        self.busy = true;
        let session = self.session.clone();
        cx.spawn(async move |this, cx| {
            let status = cx
                .background_executor()
                .spawn(async move { with_session(&session, Session::unlock_status) })
                .await;
            this.update(cx, |this, cx| {
                this.busy = false;
                match status {
                    Ok(status) if status.unlocked => this.start_testing(cx),
                    Ok(status) => {
                        this.unlock_reason = UnlockReason::Test;
                        this.overlay = Some(Overlay::Unlock {
                            keys: status.keys,
                            started: false,
                            remaining: UNLOCK_STEPS,
                        });
                    }
                    Err(error) => this.notify_user(error.to_string(), true, cx),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    pub fn start_testing(&mut self, cx: &mut Context<Self>) {
        let session = self.session.clone();
        let task = cx.spawn(async move |this, cx| {
            loop {
                let session = session.clone();
                let held: Result<_, SessionError> = cx
                    .background_executor()
                    .spawn(async move { with_session(&session, Session::pressed_keys) })
                    .await;
                let goes_on = this.update(cx, |this, cx| match held {
                    Ok(held) => {
                        if this.tester.held != held {
                            for &(row, col) in &held {
                                if !this.tester.held.contains(&(row, col)) {
                                    this.stats.record(row, col, this.layer);
                                }
                            }
                            this.stats_store.save(&this.stats);
                            this.tester.seen.extend(&held);
                            this.tester.held = held;
                            cx.notify();
                        }
                        true
                    }
                    Err(error) => {
                        this.close_tester(cx);
                        this.notify_user(error.to_string(), true, cx);
                        false
                    }
                });
                if !matches!(goes_on, Ok(true)) {
                    return;
                }
                cx.background_executor().timer(POLL).await;
            }
        });
        self.tester = Tester {
            task: Some(task),
            ..Tester::default()
        };
        self.overlay = Some(Overlay::Tester);
        cx.notify();
    }

    pub fn is_testing(&self) -> bool {
        self.tester.task.is_some()
    }

    pub fn close_tester(&mut self, cx: &mut Context<Self>) {
        self.overlay = None;
        if let Some(task) = self.tester.task.take() {
            let session = self.session.clone();
            cx.background_executor()
                .spawn(async move { with_session(&session, Session::lock).ok() })
                .detach();
            cx.spawn(async move |_, _| drop(task)).detach();
        }
        cx.notify();
    }

    pub fn tester_panel(&self, cx: &Context<Self>) -> Div {
        let theme = self.theme;
        let Some(info) = &self.info else {
            return div();
        };
        let definition = &info.definition;
        let mut shown = theme;
        shown.changed = theme.success;
        let keys: Vec<_> = definition
            .placements
            .iter()
            .enumerate()
            .filter_map(|(index, placement)| match placement.control {
                Control::Key { row, col } => {
                    let code = self.base_code(placement.control);
                    let held = self.tester.held.contains(&(row, col));
                    let seen = self.tester.seen.contains(&(row, col));
                    Some(self.key(index, *placement, code, held, seen, UNIT, shown))
                }
                Control::Encoder { .. } => None,
            })
            .collect();
        let (total, seen) = (keys.len(), self.tester.seen.len());
        div()
            .child(title("Key test"))
            .child(div().text_color(theme.muted).child(t(
                "Press every key, one by one. A key that never lights up, or lights up another, has a problem.",
            )))
            .child(
                div().p_4().rounded(px(16.)).bg(theme.control).child(
                    div()
                        .relative()
                        .w(px(definition.width * UNIT))
                        .h(px(definition.height * UNIT))
                        .children(keys),
                ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if seen >= total { theme.success } else { theme.text })
                            .child(t(format!("{seen} of {total} keys answered"))),
                    )
                    .child(button(
                        &theme,
                        "close-tester",
                        None,
                        "Done",
                        ButtonKind::Primary,
                        cx.listener(|this, _, _, cx| this.close_tester(cx)),
                    )),
            )
    }
}
