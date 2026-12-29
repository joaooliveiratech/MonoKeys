use crate::{
    app::MonoKeys,
    gallery::{Tile, moving_picture, picture_card},
    i18n::t,
    icons::{Icon, icon},
    screens::Screens,
    text_input::forget_selection,
    widgets::{ButtonKind, button, chip, text_field},
};
use gpui::{
    AnyElement, Context, Div, FocusHandle, FontWeight, KeyDownEvent, SharedString, Task, Window,
    div, prelude::*, px,
};
use monokeys_core::{domain::screen::Bitmap, usecase::studio::WebGif};
use std::time::Duration;

const BATCH: usize = 6;
const WORKERS: usize = 2;
const STEP: u32 = 100;
const LONGEST_THEME: usize = 40;
const SAME_PICTURE: usize = 40;
const THEMES: [&str; 8] = [
    "cat", "robot", "ghost", "rocket", "heart", "dragon", "skull", "fire",
];

pub struct Web {
    pub theme: String,
    pub focus: FocusHandle,
    pub found: Vec<WebGif>,
    pub checked: usize,
    pub candidates: usize,
    pub searching: bool,
    pub problem: Option<SharedString>,
    searched: String,
    page: usize,
    elapsed: u32,
    workers: Vec<Task<()>>,
    player: Option<Task<()>>,
}

impl Web {
    pub fn new(focus: FocusHandle) -> Self {
        Self {
            theme: String::new(),
            focus,
            found: Vec::new(),
            checked: 0,
            candidates: 0,
            searching: false,
            problem: None,
            searched: String::new(),
            page: 0,
            elapsed: 0,
            workers: Vec::new(),
            player: None,
        }
    }

    fn is_new(&self, gif: &WebGif) -> bool {
        let first = &gif.frames[0].0;
        self.found
            .iter()
            .all(|known| differences(&known.frames[0].0, first) > SAME_PICTURE)
    }
}

fn differences(one: &Bitmap, other: &Bitmap) -> usize {
    (0..one.height)
        .flat_map(|y| (0..one.width).map(move |x| (x, y)))
        .filter(|&(x, y)| one.is_lit(x, y) != other.is_lit(x, y))
        .count()
}

impl Screens {
    pub fn show_web(&mut self, shown: bool, cx: &mut Context<Self>) {
        self.on_web = shown;
        if !shown {
            self.leave_web();
        }
        cx.notify();
    }

    pub fn leave_web(&mut self) {
        self.on_web = false;
        self.web = Web::new(self.web.focus.clone());
    }

    pub fn search_theme(&mut self, theme: &str, cx: &mut Context<Self>) {
        self.web.theme = theme.to_owned();
        forget_selection(&self.web.focus);
        self.search_web(cx);
    }

    pub fn search_web(&mut self, cx: &mut Context<Self>) {
        let theme = self.web.theme.trim().to_owned();
        if theme.is_empty() {
            return;
        }
        self.web = Web {
            theme: self.web.theme.clone(),
            searched: theme,
            ..Web::new(self.web.focus.clone())
        };
        self.fetch_page(cx);
    }

    pub fn more_from_web(&mut self, cx: &mut Context<Self>) {
        if !self.web.searching {
            self.web.page += 1;
            self.fetch_page(cx);
        }
    }

    fn fetch_page(&mut self, cx: &mut Context<Self>) {
        self.web.searching = true;
        self.web.problem = None;
        let (theme, page) = (self.web.searched.clone(), self.web.page);
        let studio = self.studio.clone();
        self.web.workers = vec![cx.spawn(async move |this, cx| {
            let ids = cx
                .background_executor()
                .spawn(async move { studio.search_web(&theme, page) })
                .await;
            this.update(cx, |this, cx| {
                match ids {
                    Ok(ids) => this.check_found(ids, cx),
                    Err(error) => {
                        this.web.searching = false;
                        this.web.page = this.web.page.saturating_sub(1);
                        this.web.problem = Some(t(error.to_string()));
                    }
                }
                cx.notify();
            })
            .ok();
        })];
        cx.notify();
    }

    fn check_found(&mut self, ids: Vec<String>, cx: &mut Context<Self>) {
        let goal = self.web.candidates + ids.len();
        self.web.candidates = goal;
        self.web.searching = !ids.is_empty();
        let screens = self.project.screens_per_picture();
        let batches: Vec<Vec<String>> = ids.chunks(BATCH).map(<[String]>::to_vec).collect();
        for worker in 0..WORKERS {
            let mine: Vec<_> = batches
                .iter()
                .skip(worker)
                .step_by(WORKERS)
                .cloned()
                .collect();
            let studio = self.studio.clone();
            self.web.workers.push(cx.spawn(async move |this, cx| {
                for batch in mine {
                    let (studio, count) = (studio.clone(), batch.len());
                    let readable = cx
                        .background_executor()
                        .spawn(async move { studio.readable_from_web(&batch, screens) })
                        .await;
                    let shown = this.update(cx, |this, cx| {
                        this.web.checked += count;
                        this.web.searching = this.web.checked < goal;
                        for gif in readable.unwrap_or_default() {
                            if this.web.is_new(&gif) {
                                this.web.found.push(gif);
                            }
                        }
                        this.play_web(cx);
                        cx.notify();
                    });
                    if shown.is_err() {
                        return;
                    }
                }
            }));
        }
    }

    fn play_web(&mut self, cx: &mut Context<Self>) {
        if self.web.player.is_some() || self.web.found.is_empty() {
            return;
        }
        self.web.player = Some(cx.spawn(async move |this, cx| {
            loop {
                let step = Duration::from_millis(u64::from(STEP));
                cx.background_executor().timer(step).await;
                let playing = this.update(cx, |this, cx| {
                    this.web.elapsed = this.web.elapsed.wrapping_add(STEP);
                    cx.notify();
                });
                if playing.is_err() {
                    return;
                }
            }
        }));
    }

    pub fn use_from_web(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(gif) = self.web.found.get(index).cloned() else {
            return;
        };
        let theme = self.web.searched.clone();
        let screens = self.project.screens_per_picture();
        let (studio, side) = (self.studio.clone(), self.source_side());
        cx.spawn(async move |this, cx| {
            let kept = cx
                .background_executor()
                .spawn(async move { studio.keep_from_web(&gif, &theme, screens) })
                .await;
            this.update(cx, |this, cx| match kept {
                Ok(path) => this.import(side, path, cx),
                Err(error) => {
                    this.web.problem = Some(t(error.to_string()));
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    pub fn web_search_field(&self, window: &Window, cx: &Context<Self>) -> Div {
        let theme = self.theme;
        div()
            .flex()
            .gap_2()
            .child(
                text_field(
                    &theme,
                    "web-search",
                    &self.web.focus,
                    &self.web.theme,
                    t("A theme, such as cat or rocket"),
                    window,
                    cx.listener(|this, event: &KeyDownEvent, _, cx| {
                        if event.keystroke.key == "enter" {
                            cx.stop_propagation();
                            this.search_web(cx);
                            return;
                        }
                        let focus = this.web.focus.clone();
                        let mut wanted = this.web.theme.clone();
                        if MonoKeys::edit_text(&mut wanted, &focus, event, cx, false) {
                            cx.stop_propagation();
                            if wanted.chars().count() <= LONGEST_THEME {
                                this.web.theme = wanted;
                            }
                            cx.notify();
                        }
                    }),
                )
                .w(px(250.)),
            )
            .child(button(
                &theme,
                "search-web",
                Some(Icon::Search),
                "Search",
                ButtonKind::Primary,
                cx.listener(|this, _, _, cx| this.search_web(cx)),
            ))
    }

    fn web_welcome(&self, cx: &Context<Self>) -> Div {
        let theme = self.theme;
        let themes = THEMES.map(|word| {
            chip(
                &theme,
                word,
                None,
                word,
                false,
                cx.listener(move |this, _, _, cx| this.search_theme(word, cx)),
            )
        });
        div()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_4()
            .child(icon(Icon::Search, 34., theme.muted))
            .child(
                div()
                    .text_size(px(17.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t("Find a GIF for your screen")),
            )
            .child(
                div()
                    .max_w(px(470.))
                    .text_center()
                    .text_color(theme.muted)
                    .child(t("MonoKeys downloads the results, converts each one and shows only those that stay clear in 32×128 black and white.")),
            )
            .child(
                div()
                    .max_w(px(520.))
                    .flex()
                    .flex_wrap()
                    .justify_center()
                    .gap_2()
                    .children(themes),
            )
    }

    pub fn web_results(&self, columns: u16, cx: &Context<Self>) -> Div {
        let theme = self.theme;
        let web = &self.web;
        let tiles = web.found.iter().enumerate().map(|(index, gif)| {
            let picture = moving_picture(gif.at(web.elapsed).clone()).into_any_element();
            picture_card(&theme, ("web-gif", index), gif.frames[0].0.width, picture)
                .on_click(cx.listener(move |this, _, _, cx| this.use_from_web(index, cx)))
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.accent)
                        .child(t("Use")),
                )
        });
        let status = if web.searching && web.candidates == 0 {
            t("Searching…")
        } else if web.searching {
            t(format!("Checking {} of {}…", web.checked, web.candidates))
        } else {
            t(format!(
                "{} fit the screen, out of {}",
                web.found.len(),
                web.candidates
            ))
        };
        let nothing = !web.searching && web.found.is_empty();
        let started = !web.searched.is_empty();
        div()
            .flex_1()
            .flex()
            .flex_col()
            .gap_4()
            .children(
                web.problem
                    .clone()
                    .map(|problem| div().text_color(theme.danger).child(problem)),
            )
            .when(!started, |page| page.child(self.web_welcome(cx)))
            .when(started && web.problem.is_none(), |page| {
                page.child(div().text_color(theme.muted).child(status))
            })
            .when(started && nothing && web.problem.is_none(), |page| {
                page.child(div().child(t(
                    "Nothing stays clear on this screen. Try another word, in English.",
                )))
            })
            .child(Tile::grid(columns).children(tiles))
            .when(started && !web.searching, |page| {
                page.child(div().flex().justify_center().child(button(
                    &theme,
                    "more-web",
                    None,
                    "Search more",
                    ButtonKind::Plain,
                    cx.listener(|this, _, _, cx| this.more_from_web(cx)),
                )))
            })
    }

    pub fn web_notice(&self) -> AnyElement {
        div()
            .flex_none()
            .text_size(px(11.5))
            .text_color(self.theme.muted)
            .child(t("Only the word you search goes to GifCities, from the Internet Archive, and only when you search. The GIFs come from old GeoCities pages and belong to their authors: keep them for personal use."))
            .into_any_element()
    }
}
