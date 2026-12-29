use crate::{
    app::{MonoKeys, Overlay},
    i18n::t,
    icons::Icon,
    navigation::Navigable,
    overlays::{describe, title},
    text_input::{self, forget_selection},
    widgets::{ButtonKind, button, icon_button, text_field, toggle},
};
use gpui::{
    AnyElement, Context, Div, FontWeight, KeyDownEvent, SharedString, Window, div, prelude::*, px,
};
use monokeys_core::{
    adapters::{backup, profiles::NAME_LENGTH},
    domain::{screen::Project, snapshot::Snapshot},
};
use std::path::PathBuf;

const LISTED_BACKUPS: usize = 40;
const LISTED_DIFFERENCES: usize = 6;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SavedKind {
    Backups,
    Profiles,
}

pub enum ProfileQuestion {
    Replace(String),
    Remove { name: String, path: PathBuf },
}

pub struct SavedEntry {
    pub title: String,
    pub path: PathBuf,
    pub snapshot: Option<Snapshot>,
    pub screens: Option<Project>,
    pub differences: usize,
    pub lines: Vec<SharedString>,
}

impl MonoKeys {
    pub fn open_saved(&mut self, kind: SavedKind, cx: &mut Context<Self>) {
        let Some(uid) = self.info.as_ref().map(|info| info.uid) else {
            return;
        };
        if self.busy || self.overlay.is_some() {
            return;
        }
        self.overlay = Some(Overlay::Saved(kind));
        self.saved = None;
        self.expanded = None;
        let (folder, profiles) = (self.backups.clone(), self.profiles.clone());
        cx.spawn(async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move {
                    match kind {
                        SavedKind::Backups => backup::list(&folder, uid)
                            .into_iter()
                            .take(LISTED_BACKUPS)
                            .filter_map(|(taken, path)| {
                                let snapshot = backup::read(&path).ok()?;
                                let title = taken.format("%Y-%m-%d  %H:%M").to_string();
                                Some((title, path, snapshot, None))
                            })
                            .collect(),
                        SavedKind::Profiles => profiles
                            .list()
                            .into_iter()
                            .map(|(path, profile)| {
                                (profile.name, path, profile.snapshot, profile.screens)
                            })
                            .collect::<Vec<_>>(),
                    }
                })
                .await;
            this.update(cx, |this, cx| {
                this.saved = Some(
                    found
                        .into_iter()
                        .map(|(title, path, snapshot, screens)| {
                            this.compare(title, path, snapshot, screens)
                        })
                        .collect(),
                );
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn compare(
        &self,
        title: String,
        path: PathBuf,
        snapshot: Snapshot,
        screens: Option<Project>,
    ) -> SavedEntry {
        let editor = self.editor.as_ref();
        let snapshot = editor.and_then(|editor| editor.adapted(snapshot));
        let changes = match (editor, &snapshot) {
            (Some(editor), Some(snapshot)) => editor.draft().changes_to(snapshot),
            _ => Vec::new(),
        };
        let lines = changes.iter().take(LISTED_DIFFERENCES);
        SavedEntry {
            title,
            path,
            differences: changes.len(),
            lines: lines.map(|change| t(describe(change))).collect(),
            snapshot,
            screens,
        }
    }

    pub fn load_saved(&mut self, index: usize, cx: &mut Context<Self>) {
        let (snapshot, screens) = match self.saved.as_ref().and_then(|saved| saved.get(index)) {
            Some(entry) => (entry.snapshot.clone(), entry.screens.clone()),
            None => return,
        };
        if let Some(project) = screens {
            self.screens
                .update(cx, |s, cx| s.apply_project(project, cx));
        }
        let (Some(snapshot), Some(editor)) = (snapshot, self.editor.as_mut()) else {
            return;
        };
        editor.load(snapshot);
        let pending = !editor.changes().is_empty();
        self.overlay = None;
        self.after_loading(cx);
        if pending {
            self.request_apply(cx);
        } else {
            self.notify_user("The keyboard already has this layout.", false, cx);
        }
        cx.notify();
    }

    pub fn save_profile(&mut self, cx: &mut Context<Self>) {
        let name = self.profile_name.trim().to_owned();
        match self.profiles.path_for(&name) {
            None => return,
            Some(path) if path.exists() => {
                self.overlay = Some(Overlay::ProfileQuestion(ProfileQuestion::Replace(name)));
            }
            Some(_) => self.write_profile(&name, cx),
        }
        cx.notify();
    }

    fn write_profile(&mut self, name: &str, cx: &mut Context<Self>) {
        let Some(editor) = &self.editor else {
            return;
        };
        let screens = self
            .profile_include_screens
            .then(|| self.screens.read(cx).project.clone());
        match self
            .profiles
            .save_with_screens(name, editor.draft(), screens)
        {
            Ok(()) => {
                self.profile_name.clear();
                forget_selection(&self.profile_focus);
                self.notify_user("Profile saved.", false, cx);
            }
            Err(error) => self.notify_user(error.to_string(), true, cx),
        }
        self.overlay = None;
        self.open_saved(SavedKind::Profiles, cx);
    }

    pub fn answer_profile_question(&mut self, cx: &mut Context<Self>) {
        match self.overlay.take() {
            Some(Overlay::ProfileQuestion(ProfileQuestion::Replace(name))) => {
                self.write_profile(&name, cx)
            }
            Some(Overlay::ProfileQuestion(ProfileQuestion::Remove { path, .. })) => {
                if let Err(error) = self.profiles.remove(&path) {
                    self.notify_user(error.to_string(), true, cx);
                }
                self.open_saved(SavedKind::Profiles, cx);
            }
            other => self.overlay = other,
        }
    }

    pub fn profile_question_panel(&self, question: &ProfileQuestion, cx: &Context<Self>) -> Div {
        let theme = self.theme;
        let (heading, name, detail, action, glyph) = match question {
            ProfileQuestion::Replace(name) => (
                "Replace this profile?",
                name,
                "What it had before is lost.",
                "Replace",
                None,
            ),
            ProfileQuestion::Remove { name, .. } => (
                "Remove this profile?",
                name,
                "The file goes to the Trash. The keyboard does not change.",
                "Remove",
                Some(Icon::Trash),
            ),
        };
        div()
            .w(px(420.))
            .child(title(heading))
            .child(div().font_weight(FontWeight::MEDIUM).child(name.clone()))
            .child(div().text_color(theme.muted).child(t(detail)))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(button(
                        &theme,
                        "keep-profile",
                        None,
                        "Cancel",
                        ButtonKind::Plain,
                        cx.listener(|this, _, _, cx| {
                            this.overlay = None;
                            this.open_saved(SavedKind::Profiles, cx);
                        }),
                    ))
                    .child(button(
                        &theme,
                        "answer-profile",
                        glyph,
                        action,
                        ButtonKind::Danger,
                        cx.listener(|this, _, _, cx| this.answer_profile_question(cx)),
                    )),
            )
    }

    pub fn saved_panel(&self, kind: SavedKind, window: &Window, cx: &Context<Self>) -> Div {
        let theme = self.theme;
        let (heading, detail, empty) = match kind {
            SavedKind::Backups => (
                "Restore a backup",
                "Compared with what is on the page now. Nothing changes on the keyboard before you confirm.",
                "No backups yet. One is made before each change.",
            ),
            SavedKind::Profiles => (
                "Profiles",
                "Whole layouts to switch between: keys, macros, combos, tap dances, lights and timing.",
                "No profiles yet. Name the current layout to save it.",
            ),
        };
        let rows: Vec<AnyElement> = match &self.saved {
            None => vec![self.saved_note("Reading…")],
            Some(saved) if saved.is_empty() => vec![self.saved_note(empty)],
            Some(saved) => saved
                .iter()
                .enumerate()
                .map(|(index, entry)| self.saved_row(kind, index, entry, cx))
                .collect(),
        };
        div()
            .w(px(580.))
            .child(title(heading))
            .child(div().text_color(theme.muted).child(t(detail)))
            .when(kind == SavedKind::Profiles, |panel| {
                panel.child(self.profile_form(window, cx)).child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(12.5))
                                .text_color(theme.muted)
                                .child(t("Include OLED screens in profile")),
                        )
                        .child(toggle(
                            &theme,
                            "profile-include-screens",
                            self.profile_include_screens,
                            cx.listener(|this, _, _, cx| {
                                this.profile_include_screens = !this.profile_include_screens;
                                cx.notify();
                            }),
                        )),
                )
            })
            .child(
                div()
                    .id("saved-list")
                    .max_h(px(330.))
                    .scrolls_to_focus("saved-list")
                    .rounded(px(12.))
                    .bg(theme.card)
                    .children(rows),
            )
            .child(
                div()
                    .flex()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(button(
                                &theme,
                                "saved-import",
                                Some(Icon::Import),
                                "Import…",
                                ButtonKind::Plain,
                                cx.listener(|this, _, _, cx| {
                                    this.overlay = None;
                                    this.import(cx)
                                }),
                            ))
                            .child(button(
                                &theme,
                                "saved-export",
                                Some(Icon::Export),
                                "Export…",
                                ButtonKind::Plain,
                                cx.listener(|this, _, _, cx| this.export(cx)),
                            )),
                    )
                    .child(button(
                        &theme,
                        "close-saved",
                        None,
                        "Done",
                        ButtonKind::Primary,
                        cx.listener(|this, _, _, cx| {
                            this.overlay = None;
                            cx.notify();
                        }),
                    )),
            )
    }

    fn profile_form(&self, window: &Window, cx: &Context<Self>) -> Div {
        let theme = self.theme;
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                text_field(
                    &theme,
                    "profile-name",
                    &self.profile_focus,
                    &self.profile_name,
                    t("Name for the current layout"),
                    window,
                    cx.listener(|this, event: &KeyDownEvent, _, cx| {
                        if event.keystroke.key == "enter" {
                            cx.stop_propagation();
                            this.save_profile(cx);
                            return;
                        }
                        let focus = this.profile_focus.clone();
                        let mut name = this.profile_name.clone();
                        if text_input::edit_text(&mut name, &focus, event, cx, false) {
                            cx.stop_propagation();
                            if name.chars().count() <= NAME_LENGTH {
                                this.profile_name = name;
                            }
                            cx.notify();
                        }
                    }),
                )
                .flex_1(),
            )
            .when(!self.profile_name.trim().is_empty(), |form| {
                form.child(button(
                    &theme,
                    "save-profile",
                    Some(Icon::Plus),
                    "Save profile",
                    ButtonKind::Primary,
                    cx.listener(|this, _, _, cx| this.save_profile(cx)),
                ))
            })
    }

    fn saved_note(&self, text: &'static str) -> AnyElement {
        div()
            .p_4()
            .text_color(self.theme.muted)
            .child(t(text))
            .into_any_element()
    }

    fn saved_row(
        &self,
        kind: SavedKind,
        index: usize,
        entry: &SavedEntry,
        cx: &Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let expanded = self.expanded == Some(index);
        let detail = match (&entry.snapshot, entry.differences) {
            (None, _) => t("Made for a different keyboard"),
            (_, 0) => t("Same as now"),
            (_, 1) => t("1 difference"),
            (_, count) => t(format!("{count} differences")),
        };
        let hidden = entry.differences - entry.lines.len();
        let (name, path) = (entry.title.clone(), entry.path.clone());
        div()
            .flex()
            .flex_col()
            .gap_2()
            .px_4()
            .py_2()
            .when(index > 0, |row| row.border_t_1().border_color(theme.border))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(entry.title.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(theme.muted)
                                    .child(detail),
                            ),
                    )
                    .when(entry.differences > 0, |row| {
                        row.child(button(
                            &theme,
                            ("see-saved", index),
                            None,
                            if expanded { "Hide" } else { "See" },
                            ButtonKind::Plain,
                            cx.listener(move |this, _, _, cx| {
                                this.expanded = (!expanded).then_some(index);
                                cx.notify();
                            }),
                        ))
                        .child(button(
                            &theme,
                            ("load-saved", index),
                            None,
                            match kind {
                                SavedKind::Backups => "Restore…",
                                SavedKind::Profiles => "Use…",
                            },
                            ButtonKind::Primary,
                            cx.listener(move |this, _, _, cx| this.load_saved(index, cx)),
                        ))
                    })
                    .when(kind == SavedKind::Profiles, |row| {
                        row.child(icon_button(
                            &theme,
                            ("remove-profile", index),
                            Icon::Trash,
                            theme.danger,
                            cx.listener(move |this, _, _, cx| {
                                this.overlay =
                                    Some(Overlay::ProfileQuestion(ProfileQuestion::Remove {
                                        name: name.clone(),
                                        path: path.clone(),
                                    }));
                                cx.notify();
                            }),
                        ))
                    }),
            )
            .when(expanded, |row| {
                row.child(
                    div()
                        .flex()
                        .flex_col()
                        .text_size(px(12.))
                        .text_color(theme.muted)
                        .children(entry.lines.clone())
                        .when(hidden > 0, |lines| {
                            lines.child(t(format!("and {hidden} more")))
                        }),
                )
            })
            .into_any_element()
    }
}
