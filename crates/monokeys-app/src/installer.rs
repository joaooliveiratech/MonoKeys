use crate::i18n::t;
use crate::{
    app::{MonoKeys, Overlay, with_session},
    overlays::title,
    widgets::{ButtonKind, button},
};
use gpui::{Context, Div, FontWeight, SharedString, Task, div, prelude::*, px, relative};
use monokeys_core::{
    domain::{
        macros,
        port::{BootDrives, BootError},
        screen::Side,
        snapshot::Snapshot,
    },
    usecase::{
        broadcast::BroadcastError,
        session::{Session, SessionError},
    },
};
use std::{path::PathBuf, sync::Arc, time::Duration};

pub const FIRMWARE: &[u8] = include_bytes!("../assets/firmware/monokeys-sofle.uf2");
const MACRO_CAPACITY: usize = 5423;
const POLL_INTERVAL: Duration = Duration::from_millis(500);
const ANSWER_POLLS: usize = 60;
const STAGES: f32 = 4.;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    Intro,
    Connect { side: Side, drive: Option<PathBuf> },
    Writing { side: Side },
    Checking { side: Side, polls: usize },
    Joining,
}

pub struct Installer {
    pub step: Step,
    pub problem: Option<SharedString>,
    backup: Option<Snapshot>,
    drives: Arc<dyn BootDrives>,
    task: Option<Task<()>>,
}

enum Finding {
    Drive(Result<Option<PathBuf>, BootError>),
    Half(Result<(), SessionError>),
    Keyboard(Result<Snapshot, SessionError>),
}

fn half(side: Side) -> &'static str {
    match side {
        Side::Left => "left",
        Side::Right => "right",
    }
}

impl Installer {
    pub fn new(drives: Arc<dyn BootDrives>) -> Self {
        Self {
            step: Step::Intro,
            problem: None,
            backup: None,
            drives,
            task: None,
        }
    }

    pub fn is_running(&self) -> bool {
        self.step != Step::Intro
    }

    fn go(&mut self, step: Step) {
        self.step = step;
        self.problem = None;
    }

    fn retry(&mut self, side: Side, problem: impl Into<SharedString>) {
        self.step = Step::Connect { side, drive: None };
        self.problem = Some(problem.into());
    }

    fn progress(&self) -> f32 {
        let done = match self.step {
            Step::Intro => 0.,
            Step::Connect {
                side: Side::Left, ..
            } => 0.5,
            Step::Writing { side: Side::Left } => 1.,
            Step::Checking {
                side: Side::Left, ..
            } => 1.5,
            Step::Connect {
                side: Side::Right, ..
            } => 2.,
            Step::Writing { side: Side::Right } => 2.5,
            Step::Checking {
                side: Side::Right, ..
            } => 3.,
            Step::Joining => 3.5,
        };
        done / STAGES
    }
}

impl MonoKeys {
    pub fn open_installer(&mut self, cx: &mut Context<Self>) {
        if self.busy || self.overlay.is_some() {
            return;
        }
        if !self.installer.is_running()
            && self
                .editor
                .as_ref()
                .is_some_and(|editor| !editor.changes().is_empty())
        {
            self.notify_user("Apply or discard your changes first.", true, cx);
            return;
        }
        self.overlay = Some(Overlay::Install);
        self.installer.task = Some(Self::follow_installation(cx));
        cx.notify();
    }

    pub fn close_installer(&mut self, cx: &mut Context<Self>) {
        if matches!(self.installer.step, Step::Writing { .. }) {
            return;
        }
        self.installer.task = None;
        self.overlay = None;
        cx.notify();
    }

    pub fn begin_installation(&mut self, cx: &mut Context<Self>) {
        if self.busy || self.installer.is_running() {
            return;
        }
        self.busy = true;
        self.installer.problem = None;
        let session = self.session.clone();
        cx.spawn(async move |this, cx| {
            let backup = cx
                .background_executor()
                .spawn(async move { with_session(&session, Session::back_up) })
                .await;
            this.update(cx, |this, cx| {
                this.busy = false;
                match backup {
                    Ok(backup) if macros::encode_all(&backup.macros, MACRO_CAPACITY).is_err() => {
                        this.installer.problem = Some(
                            "The macros do not fit in the new firmware. Shorten them first.".into(),
                        );
                    }
                    Ok(backup) => {
                        this.installer.backup = Some(backup);
                        this.installer.go(Step::Connect {
                            side: Side::Left,
                            drive: None,
                        });
                    }
                    Err(error) => {
                        this.installer.problem = Some(
                            format!("The backup failed, so nothing was changed: {error}").into(),
                        );
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    pub fn install_on_half(&mut self, cx: &mut Context<Self>) {
        let Step::Connect {
            side,
            drive: Some(drive),
        } = self.installer.step.clone()
        else {
            return;
        };
        self.installer.go(Step::Writing { side });
        let drives = self.installer.drives.clone();
        cx.spawn(async move |this, cx| {
            let installed = cx
                .background_executor()
                .spawn(async move { drives.install(&drive, FIRMWARE) })
                .await;
            this.update(cx, |this, cx| {
                match installed {
                    Ok(()) => this.installer.go(Step::Checking { side, polls: 0 }),
                    Err(error) => this.installer.retry(side, error.to_string()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn follow_installation(cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            loop {
                let Ok((step, drives, session)) = this.read_with(cx, |this, _| {
                    (
                        this.installer.step.clone(),
                        this.installer.drives.clone(),
                        this.session.clone(),
                    )
                }) else {
                    return;
                };
                let asked = step.clone();
                let finding = cx
                    .background_executor()
                    .spawn(async move {
                        Some(match asked {
                            Step::Connect { .. } => Finding::Drive(drives.find()),
                            Step::Checking { .. } => {
                                Finding::Half(with_session(&session, Session::check_connected_half))
                            }
                            Step::Joining => Finding::Keyboard(with_session(&session, |session| {
                                session.check_both_halves()?;
                                Ok(session.current().clone())
                            })),
                            Step::Intro | Step::Writing { .. } => return None,
                        })
                    })
                    .await;
                let updated = this.update(cx, |this, cx| {
                    if let Some(finding) = finding
                        && this.installer.step == step
                    {
                        this.advance_installation(finding, cx);
                    }
                });
                if updated.is_err() {
                    return;
                }
                cx.background_executor().timer(POLL_INTERVAL).await;
            }
        })
    }

    fn advance_installation(&mut self, finding: Finding, cx: &mut Context<Self>) {
        match (finding, self.installer.step.clone()) {
            (Finding::Drive(Ok(drive)), Step::Connect { side, .. }) => {
                self.installer.step = Step::Connect { side, drive };
            }
            (Finding::Drive(Err(error)), Step::Connect { side, .. }) => {
                self.installer.retry(side, error.to_string());
            }
            (Finding::Half(Ok(())), Step::Checking { side, .. }) => {
                self.installer.go(match side {
                    Side::Left => Step::Connect {
                        side: Side::Right,
                        drive: None,
                    },
                    Side::Right => Step::Joining,
                });
            }
            (Finding::Half(Err(_)), Step::Checking { side, polls }) => {
                if polls + 1 >= ANSWER_POLLS {
                    let problem =
                        format!("The {} half did not answer. Repeat the steps.", half(side));
                    self.installer.retry(side, problem);
                } else {
                    self.installer.step = Step::Checking {
                        side,
                        polls: polls + 1,
                    };
                }
            }
            (Finding::Keyboard(Ok(current)), Step::Joining) => {
                self.finish_installation(current, cx);
            }
            (
                Finding::Keyboard(Err(SessionError::Screens(BroadcastError::Unsupported))),
                Step::Joining,
            ) => {
                self.installer.problem = Some(
                    "The connected half still has the old firmware. Install it on both halves."
                        .into(),
                );
            }
            _ => {}
        }
        cx.notify();
    }

    pub fn install_again(&mut self, side: Side, cx: &mut Context<Self>) {
        self.installer.go(Step::Connect { side, drive: None });
        cx.notify();
    }

    fn finish_installation(&mut self, current: Snapshot, cx: &mut Context<Self>) {
        self.installer.task = None;
        self.installer.go(Step::Intro);
        self.overlay = None;
        let (Some(backup), Some(editor)) = (self.installer.backup.take(), self.editor.as_mut())
        else {
            return;
        };
        editor.applied(current);
        if !editor.load(backup) {
            self.notify_user(SessionError::IncompatibleLayout.to_string(), true, cx);
        } else if editor.changes().is_empty() {
            self.notify_user("The new firmware is ready on both halves.", false, cx);
        } else {
            self.overlay = Some(Overlay::Confirm);
            self.notify_user("Firmware ready. Now restore your keys.", false, cx);
        }
    }

    pub fn install_panel(&self, cx: &Context<Self>) -> Div {
        let theme = self.theme;
        let installer = &self.installer;
        let (heading, steps, status): (_, Vec<&str>, SharedString) = match &installer.step {
            Step::Intro => (
                "Install the MonoKeys firmware",
                vec![
                    "This version adds the screens, their text, the time to turn them off and up to 16 layers. After it, everything is sent with one click.",
                    "Your keys, macros and lighting are backed up now and restored at the end.",
                    "Each half is installed on its own, connected directly by USB. You will swap cables twice and press the reset button on each half.",
                    "This version has only been tested in a simulation so far. The original firmware can be put back the same way.",
                ],
                "".into(),
            ),
            Step::Connect { side, drive } => (
                match side {
                    Side::Left => "Left half",
                    Side::Right => "Right half",
                },
                match side {
                    Side::Left => vec![
                        "1.  Unplug the USB cable.",
                        "2.  With USB unplugged, remove the cable between the halves.",
                        "3.  Connect USB to the left half only.",
                        "4.  Press its reset button twice, quickly.",
                    ],
                    Side::Right => vec![
                        "1.  Unplug the USB cable from the left half.",
                        "2.  Keep the halves apart, without the cable between them.",
                        "3.  Connect USB to the right half only.",
                        "4.  Press its reset button twice, quickly.",
                    ],
                },
                if drive.is_some() {
                    format!("The {} half is ready.", half(*side)).into()
                } else {
                    "Waiting for the half to enter install mode…".into()
                },
            ),
            Step::Writing { side } => (
                "Installing",
                vec!["Do not touch the cables."],
                format!("Copying to the {} half…", half(*side)).into(),
            ),
            Step::Checking { side, .. } => (
                "Checking",
                vec!["Leave this half connected."],
                format!("Waiting for the {} half to answer…", half(*side)).into(),
            ),
            Step::Joining => (
                "Join the halves",
                vec![
                    "1.  Unplug the USB cable.",
                    "2.  With USB unplugged, connect the cable between the halves.",
                    "3.  Connect USB to the left half.",
                    "If nothing happens after a few seconds, reinstall the halves one at a time.",
                ],
                "Waiting for both halves to answer…".into(),
            ),
        };
        let danger = matches!(
            installer.step,
            Step::Intro | Step::Connect { .. } | Step::Joining
        );
        let actions = div().flex().justify_end().gap_2();
        let actions = match &installer.step {
            Step::Writing { .. } => actions,
            Step::Intro => actions
                .child(self.close_installer_button("Cancel", cx))
                .child(button(
                    &theme,
                    "begin-install",
                    None,
                    "Back Up and Start",
                    ButtonKind::Primary,
                    cx.listener(|this, _, _, cx| this.begin_installation(cx)),
                )),
            Step::Connect { side, drive } => actions
                .child(self.close_installer_button("Continue Later", cx))
                .when(drive.is_some(), |actions| {
                    actions.child(button(
                        &theme,
                        "install-half",
                        None,
                        format!("Install on the {} Half", side.title()),
                        ButtonKind::Primary,
                        cx.listener(|this, _, _, cx| this.install_on_half(cx)),
                    ))
                }),
            Step::Checking { .. } => {
                actions.child(self.close_installer_button("Continue Later", cx))
            }
            Step::Joining => actions
                .child(self.close_installer_button("Continue Later", cx))
                .children(Side::ALL.map(|side| {
                    button(
                        &theme,
                        ("install-again", side.index()),
                        None,
                        format!("Reinstall {}", side.title()),
                        ButtonKind::Plain,
                        cx.listener(move |this, _, _, cx| this.install_again(side, cx)),
                    )
                })),
        };
        div()
            .w(px(520.))
            .child(title(heading))
            .child(
                div()
                    .h(px(6.))
                    .w_full()
                    .rounded_full()
                    .bg(theme.control)
                    .child(
                        div()
                            .h_full()
                            .rounded_full()
                            .bg(theme.accent)
                            .w(relative(installer.progress())),
                    ),
            )
            .child(div().flex().flex_col().gap_2().children(steps.into_iter().map(t)))
            .when(danger, |panel| {
                panel.child(
                    div()
                        .p_3()
                        .rounded(px(12.))
                        .bg(theme.danger.opacity(0.12))
                        .text_color(theme.danger)
                        .child(t("Never connect or remove the cable between the halves while USB is plugged in. It can burn the controllers.")),
                )
            })
            .when(!status.is_empty(), |panel| {
                panel.child(div().font_weight(FontWeight::SEMIBOLD).child(t(status)))
            })
            .children(
                installer
                    .problem
                    .clone()
                    .map(|problem| div().text_color(theme.danger).child(t(problem))),
            )
            .child(actions)
    }

    fn close_installer_button(&self, label: &'static str, cx: &Context<Self>) -> impl IntoElement {
        button(
            &self.theme,
            "close-install",
            None,
            label,
            ButtonKind::Plain,
            cx.listener(|this, _, _, cx| this.close_installer(cx)),
        )
    }
}
