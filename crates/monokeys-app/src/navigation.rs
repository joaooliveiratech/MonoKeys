use crate::theme::Theme;
use gpui::{
    Action, App, Bounds, BoxShadow, Div, Pixels, ScrollHandle, Stateful, Window, actions, canvas,
    point, prelude::*, px,
};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
};

actions!(monokeys, [FocusNext, FocusPrevious, Reveal]);

const RING: f32 = 2.;
const MARGIN: f32 = 12.;

thread_local! {
    static FOCUSED: Cell<Option<Bounds<Pixels>>> = const { Cell::new(None) };
    static SCROLLS: RefCell<HashMap<&'static str, ScrollHandle>> = RefCell::default();
}

pub fn focused_bounds() -> Option<Bounds<Pixels>> {
    FOCUSED.get()
}

pub fn reveal_focus(window: &mut Window, cx: &mut App) {
    FOCUSED.set(None);
    window.dispatch_action(Reveal.boxed_clone(), cx);
}

fn correction(viewport: Bounds<Pixels>, target: Bounds<Pixels>) -> Pixels {
    let above = viewport.top() + px(MARGIN) - target.top();
    let below = target.bottom() + px(MARGIN) - viewport.bottom();
    if above > px(0.) {
        above
    } else if below > px(0.) {
        -below
    } else {
        px(0.)
    }
}

pub trait Navigable {
    fn reachable(self, theme: &Theme) -> Self;
    fn reports_focus(self) -> Self;
    fn scrolls_to_focus(self, id: &'static str) -> Self;
}

impl Navigable for Stateful<Div> {
    fn reachable(self, theme: &Theme) -> Self {
        let ring = BoxShadow {
            color: theme.text,
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(RING),
            inset: true,
        };
        self.tab_index(0)
            .focus_visible(move |style| style.shadow(vec![ring]))
            .reports_focus()
    }

    fn reports_focus(self) -> Self {
        let bounds: Rc<Cell<Option<Bounds<Pixels>>>> = Rc::default();
        let measured = bounds.clone();
        let probe = canvas(move |area, _, _| measured.set(Some(area)), |_, _, _, _| {});
        self.on_action(move |_: &Reveal, window, cx| {
            if FOCUSED.get().is_none() {
                FOCUSED.set(bounds.get());
            }
            window.refresh();
            cx.propagate();
        })
        .child(probe.absolute().top_0().left_0().size_full())
    }

    fn scrolls_to_focus(self, id: &'static str) -> Self {
        let handle = SCROLLS.with_borrow_mut(|scrolls| scrolls.entry(id).or_default().clone());
        self.overflow_y_scroll()
            .track_scroll(&handle)
            .on_action(move |_: &Reveal, window, cx| {
                if let Some(target) = FOCUSED.get() {
                    let correction = correction(handle.bounds(), target);
                    let offset = handle.offset();
                    handle.set_offset(point(offset.x, (offset.y + correction).min(px(0.))));
                    window.refresh();
                }
                cx.propagate();
            })
    }
}
