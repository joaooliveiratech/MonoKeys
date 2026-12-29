use crate::i18n::t;
use crate::{
    icons::{Icon, icon},
    navigation::Navigable,
    theme::{SPRING, Theme},
};
use gpui::{
    AnimationExt, AnyElement, App, Background, Bounds, ClickEvent, Div, ElementId, FocusHandle,
    FontWeight, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    SharedString, SpringAnimation, Stateful, Window, canvas, div, prelude::*, px, relative,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

const THUMB: f32 = 20.;
const TRACK: f32 = 10.;
const PLAIN_TRACK: f32 = 5.;

pub enum ButtonKind {
    Primary,
    Plain,
    Danger,
}

pub fn button(
    theme: &Theme,
    id: impl Into<ElementId>,
    glyph: Option<Icon>,
    label: impl Into<SharedString>,
    kind: ButtonKind,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let (background, hover, text) = match kind {
        ButtonKind::Primary => (theme.accent, theme.accent.opacity(0.85), theme.on_accent),
        ButtonKind::Plain => (theme.control, theme.control_hover, theme.text),
        ButtonKind::Danger => (
            theme.danger.opacity(0.14),
            theme.danger.opacity(0.26),
            theme.danger,
        ),
    };
    div()
        .id(id)
        .flex_none()
        .px(px(14.))
        .h(px(32.))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(7.))
        .rounded_full()
        .bg(background)
        .text_color(text)
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .active(|style| style.opacity(0.7))
        .reachable(theme)
        .on_click(on_click)
        .children(glyph.map(|glyph| icon(glyph, 15., text)))
        .child(t(label))
}

pub fn chip(
    theme: &Theme,
    id: impl Into<ElementId>,
    glyph: Option<Icon>,
    label: impl Into<SharedString>,
    active: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let (background, hover, text) = if active {
        (theme.accent, theme.accent, theme.on_accent)
    } else {
        (theme.control, theme.control_hover, theme.text)
    };
    div()
        .id(id)
        .flex_none()
        .px_3()
        .h(px(28.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded_full()
        .bg(background)
        .text_color(text)
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .reachable(theme)
        .on_click(on_click)
        .children(glyph.map(|glyph| icon(glyph, 13., text)))
        .child(t(label))
}

pub fn tab(
    theme: &Theme,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let theme = *theme;
    div()
        .id(id)
        .flex_none()
        .px(px(11.))
        .h(px(28.))
        .flex()
        .items_center()
        .rounded_full()
        .text_size(px(12.5))
        .text_color(theme.muted)
        .cursor_pointer()
        .map(|tab| {
            if active {
                tab.bg(theme.control_hover)
                    .text_color(theme.text)
                    .font_weight(FontWeight::SEMIBOLD)
            } else {
                tab.hover(move |style| style.bg(theme.control).text_color(theme.text))
            }
        })
        .reachable(&theme)
        .on_click(on_click)
        .child(t(label))
}

pub fn heading(
    theme: &Theme,
    title: impl Into<SharedString>,
    detail: impl Into<SharedString>,
) -> Div {
    div()
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(
            div()
                .text_size(px(24.))
                .line_height(px(30.))
                .font_weight(FontWeight::BOLD)
                .child(t(title)),
        )
        .child(
            div()
                .text_size(px(13.))
                .text_color(theme.muted)
                .child(t(detail)),
        )
}

pub fn section(theme: &Theme, title: &'static str) -> Div {
    div()
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.muted)
        .child(t(title))
}

pub fn segmented(theme: &Theme, tabs: impl IntoIterator<Item = Stateful<Div>>) -> Div {
    div()
        .flex()
        .flex_none()
        .p(px(2.))
        .rounded_full()
        .bg(theme.control)
        .children(tabs)
}

pub fn setting(label: &'static str, control: impl IntoElement) -> Div {
    div()
        .flex()
        .items_center()
        .flex_wrap()
        .gap_y_2()
        .justify_between()
        .gap_3()
        .child(div().flex_none().child(t(label)))
        .child(control)
}

pub fn group(theme: &Theme, rows: impl IntoIterator<Item = Div>) -> Div {
    let border = theme.border;
    div()
        .flex()
        .flex_col()
        .rounded(px(14.))
        .bg(theme.card)
        .border_1()
        .border_color(border)
        .children(rows.into_iter().enumerate().map(|(index, row)| {
            div()
                .px(px(14.))
                .py(px(6.))
                .min_h(px(42.))
                .flex()
                .flex_col()
                .justify_center()
                .when(index > 0, |line| line.border_t_1().border_color(border))
                .child(row)
        }))
}

pub fn card(theme: &Theme) -> Div {
    div()
        .rounded(px(20.))
        .bg(theme.card)
        .border_1()
        .border_color(theme.border)
        .p_5()
}

pub fn stepper(
    theme: &Theme,
    id: &'static str,
    index: usize,
    value: impl Into<SharedString>,
    less: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    more: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    let theme = *theme;
    let end = |side: usize, glyph: Icon| {
        div()
            .id((id, index * 2 + side))
            .size(px(28.))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .cursor_pointer()
            .hover(move |style| style.bg(theme.control_hover))
            .active(|style| style.opacity(0.6))
            .reachable(&theme)
            .child(icon(glyph, 14., theme.text))
    };
    div()
        .flex_none()
        .flex()
        .items_center()
        .p(px(2.))
        .rounded_full()
        .bg(theme.control)
        .child(end(0, Icon::Minus).on_click(less))
        .child(
            div()
                .w(px(68.))
                .text_center()
                .font_weight(FontWeight::MEDIUM)
                .child(value.into()),
        )
        .child(end(1, Icon::Plus).on_click(more))
}

thread_local! {
    static DRAGGED: RefCell<Option<ElementId>> = const { RefCell::new(None) };
}

fn stepped(value: f32, step: f32, event: &KeyDownEvent) -> Option<f32> {
    let modifiers = event.keystroke.modifiers;
    if modifiers.platform || modifiers.control {
        return None;
    }
    let step = if modifiers.shift { step * 10. } else { step };
    let next = match event.keystroke.key.as_str() {
        "left" | "down" => value - step,
        "right" | "up" => value + step,
        "home" => 0.,
        "end" => 1.,
        _ => return None,
    };
    Some(next.clamp(0., 1.))
}

pub fn slider(
    theme: &Theme,
    id: impl Into<ElementId>,
    value: f32,
    step: f32,
    mut fills: Vec<Background>,
    on_change: impl Fn(f32, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let id = id.into();
    let track: Rc<Cell<Bounds<Pixels>>> = Rc::default();
    let on_change = Rc::new(on_change);
    let fraction = {
        let track = track.clone();
        move |x: Pixels| {
            let bounds = track.get();
            let travel = (bounds.size.width - px(THUMB)).max(px(1.));
            ((x - bounds.origin.x - px(THUMB / 2.)) / travel).clamp(0., 1.)
        }
    };
    let (pressed_id, dragged_id) = (id.clone(), id.clone());
    let (press, drag) = (fraction.clone(), fraction);
    let (typed, dragged) = (on_change.clone(), on_change.clone());
    let plain = fills.is_empty();
    if plain {
        fills.push(theme.control_hover.into());
    }
    let last = fills.len() - 1;
    let thickness = if plain { PLAIN_TRACK } else { TRACK };
    let segments = fills.into_iter().enumerate().map(|(index, fill)| {
        div()
            .flex_1()
            .h_full()
            .bg(fill)
            .when(index == 0, |segment| segment.rounded_l(px(thickness / 2.)))
            .when(index == last, |segment| {
                segment.rounded_r(px(thickness / 2.))
            })
    });
    div()
        .id(id)
        .relative()
        .flex_1()
        .h(px(THUMB + 4.))
        .cursor_pointer()
        .on_mouse_down(
            MouseButton::Left,
            move |event: &MouseDownEvent, window, cx| {
                DRAGGED.set(Some(pressed_id.clone()));
                on_change(press(event.position.x), window, cx)
            },
        )
        .reachable(theme)
        .rounded(px(THUMB / 2.))
        .on_key_down(move |event, window, cx| {
            if let Some(next) = stepped(value, step, event) {
                cx.stop_propagation();
                typed(next, window, cx);
            }
        })
        .child(
            canvas(
                move |bounds, _, _| track.set(bounds),
                move |_, _, window, _| {
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                        let held = DRAGGED.with_borrow(|held| held.as_ref() == Some(&dragged_id));
                        if !phase.bubble() || !held {
                            return;
                        }
                        if event.pressed_button == Some(MouseButton::Left) {
                            dragged(drag(event.position.x), window, cx)
                        } else {
                            DRAGGED.set(None);
                        }
                    });
                    window.on_mouse_event(|_: &MouseUpEvent, _, _, _| DRAGGED.set(None));
                },
            )
            .absolute()
            .size_full(),
        )
        .child(
            div()
                .absolute()
                .top(px((THUMB + 4. - thickness) / 2.))
                .w_full()
                .h(px(thickness))
                .flex()
                .children(segments),
        )
        .when(plain, |slider| {
            slider.child(
                div()
                    .absolute()
                    .top(px((THUMB + 4. - thickness) / 2.))
                    .w(relative(value))
                    .h(px(thickness))
                    .rounded_full()
                    .bg(theme.accent),
            )
        })
        .child(
            div()
                .absolute()
                .top(px(2.))
                .left_0()
                .right(px(THUMB))
                .h(px(THUMB))
                .child(
                    div()
                        .absolute()
                        .left(relative(value))
                        .size(px(THUMB))
                        .rounded_full()
                        .bg(gpui::white())
                        .border_1()
                        .border_color(theme.border)
                        .shadow_md(),
                ),
        )
}

pub fn labelled(theme: &Theme, label: &'static str, value: String, control: AnyElement) -> Div {
    div()
        .flex()
        .items_center()
        .gap_4()
        .child(
            div()
                .w(px(76.))
                .flex_none()
                .font_weight(FontWeight::MEDIUM)
                .child(t(label)),
        )
        .child(control)
        .child(
            div()
                .w(px(40.))
                .flex_none()
                .text_right()
                .text_size(px(12.))
                .text_color(theme.muted)
                .child(value),
        )
}

pub fn toggle(
    theme: &Theme,
    id: impl Into<ElementId>,
    on: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .w(px(44.))
        .h(px(26.))
        .p(px(3.))
        .rounded_full()
        .bg(if on {
            theme.accent
        } else {
            theme.control_hover
        })
        .cursor_pointer()
        .reachable(theme)
        .on_click(on_click)
        .child(
            div()
                .size(px(20.))
                .rounded_full()
                .bg(gpui::white())
                .shadow_sm()
                .with_spring(
                    "thumb",
                    SpringAnimation::new(SPRING).to(px(if on { 18. } else { 0. })),
                    |thumb, offset| thumb.ml(offset),
                ),
        )
}

pub fn text_field(
    theme: &Theme,
    id: impl Into<ElementId>,
    focus: &FocusHandle,
    text: &str,
    hint: impl Into<SharedString>,
    window: &Window,
    on_key: impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    crate::text_input::render_text_field(theme, id, focus, text, hint, window, on_key)
}

pub fn icon_button(
    theme: &Theme,
    id: impl Into<ElementId>,
    glyph: Icon,
    color: gpui::Hsla,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let hover = theme.control_hover;
    div()
        .id(id)
        .flex_none()
        .size(px(26.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .reachable(theme)
        .on_click(move |event, window, cx| {
            cx.stop_propagation();
            on_click(event, window, cx)
        })
        .child(icon(glyph, 15., color))
}
