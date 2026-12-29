use crate::{
    app::MonoKeys,
    navigation::Navigable,
    pages::shade,
    theme::{SPRING, Theme},
};
use gpui::{
    Animation, AnimationExt, AnyElement, Background, BorderStyle, Bounds, Context, FontWeight,
    Hsla, KeyDownEvent, Keystroke, PathBuilder, Pixels, Point, SpringAnimation, Window, canvas,
    div, ease_out_quint, hsla, linear_color_stop, linear_gradient, point, prelude::*, px, quad,
    size,
};
use monokeys_core::{
    domain::{
        keycode::Keycode,
        layout::{Control, Direction, Placement},
        lighting::simulate,
        snapshot::Lighting,
    },
    usecase::editor::Slot,
};
use std::time::Duration;

const CIRCLE_HANDLE: f32 = 0.552_284_8;
const KEYBOARD_SHARE: f32 = 0.46;
const KEY_GAP: f32 = 5.;
const KEY_RADIUS: f32 = 11.;
const KEY_DEPTH: f32 = 3.;
const LAYER_WAVE: Duration = Duration::from_millis(520);
const WAVE_SPREAD: f32 = 0.55;

struct KeyFace {
    top: Hsla,
    side: Hsla,
    shine: Hsla,
    ring: Option<Hsla>,
}

fn rounded_path(
    center: Point<Pixels>,
    width: f32,
    height: f32,
    radius: f32,
    degrees: f32,
) -> Option<gpui::Path> {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let at = |x: f32, y: f32| {
        point(
            center.x + px(x * cos - y * sin),
            center.y + px(x * sin + y * cos),
        )
    };
    let (right, bottom) = (width / 2., height / 2.);
    let (left, top) = (-right, -bottom);
    let handle = radius * (1. - CIRCLE_HANDLE);
    let mut path = PathBuilder::fill();
    path.move_to(at(left + radius, top));
    path.line_to(at(right - radius, top));
    path.cubic_bezier_to(
        at(right, top + radius),
        at(right - handle, top),
        at(right, top + handle),
    );
    path.line_to(at(right, bottom - radius));
    path.cubic_bezier_to(
        at(right - radius, bottom),
        at(right, bottom - handle),
        at(right - handle, bottom),
    );
    path.line_to(at(left + radius, bottom));
    path.cubic_bezier_to(
        at(left, bottom - radius),
        at(left + handle, bottom),
        at(left, bottom - handle),
    );
    path.line_to(at(left, top + radius));
    path.cubic_bezier_to(
        at(left + radius, top),
        at(left, top + handle),
        at(left + handle, top),
    );
    path.close();
    path.build().ok()
}

fn paint_cap(
    center: Point<Pixels>,
    (width, height): (f32, f32),
    radius: f32,
    degrees: f32,
    fill: Background,
    window: &mut Window,
) {
    if degrees == 0. {
        let origin = center - point(px(width / 2.), px(height / 2.));
        window.paint_quad(quad(
            Bounds::new(origin, size(px(width), px(height))),
            px(radius),
            fill,
            px(0.),
            gpui::transparent_black(),
            BorderStyle::default(),
        ));
    } else if let Some(path) = rounded_path(center, width, height, radius, degrees) {
        window.paint_path(path, fill);
    }
}

fn paint_key(
    face: KeyFace,
    bounds: Bounds<Pixels>,
    placement: Placement,
    unit: f32,
    window: &mut Window,
) {
    let width = placement.width * unit - KEY_GAP;
    let height = placement.height * unit - KEY_GAP;
    let radius = match placement.control {
        Control::Key { .. } => KEY_RADIUS,
        Control::Encoder { .. } => width.min(height) / 2.,
    };
    let center = bounds.center();
    let below = point(center.x, center.y + px(KEY_DEPTH));
    let mut cap = |center, grow: f32, fill: Background| {
        let size = (width + grow, height + grow);
        paint_cap(
            center,
            size,
            radius + grow / 2.,
            placement.rotation,
            fill,
            window,
        );
    };
    if let Some(ring) = face.ring {
        cap(center, 5., ring.into());
    }
    cap(below, 0., face.side.into());
    cap(center, 0., face.top.blend(face.shine).into());
    let raised = face.top.blend(face.shine.opacity(0.35));
    let shaded = linear_gradient(
        180.,
        linear_color_stop(raised, 0.),
        linear_color_stop(face.top, 1.),
    );
    cap(center, -2., shaded);
}

fn is_modifier(code: Keycode) -> bool {
    matches!(code.0, 0xA5..=0xC2 | 0xE0..=0xE7 | 0x28..=0x2C | 0x39 | 0x5200..=0x52FF | 0x7700..=0x7FFF)
}

fn legend_size(label: &str) -> f32 {
    match label.chars().count() {
        0..=2 => 15.,
        3..=4 => 12.5,
        5..=6 => 11.,
        _ => 9.5,
    }
}

pub fn unit_for(width: Pixels, height: Pixels, (columns, rows): (f32, f32)) -> f32 {
    let widest = f32::from(width) / columns;
    let tallest = f32::from(height) * KEYBOARD_SHARE / rows;
    widest.min(tallest).clamp(34., 62.)
}

impl MonoKeys {
    pub fn keyboard(&self, unit: f32, cx: &Context<Self>) -> AnyElement {
        let (Some(info), Some(editor)) = (&self.info, &self.editor) else {
            return div().into_any_element();
        };
        let theme = self.theme;
        let definition = &info.definition;
        let layer = self.layer;
        let glow = editor.draft().lighting;
        let keys = definition
            .placements
            .iter()
            .enumerate()
            .map(|(index, placement)| {
                let slot = Slot::Control {
                    layer,
                    control: placement.control,
                };
                let code = editor.code_at(slot).unwrap_or_default();
                let selected = self.slot == Some(slot);
                let changed = editor.is_changed(layer, placement.control);
                let delay = placement.center_x / definition.width * WAVE_SPREAD;
                self.key(index, *placement, code, selected, changed, unit, theme)
                    .on_click(cx.listener(move |this, _, _, cx| this.press_key(slot, cx)))
                    .with_animation(
                        ("layer-wave", layer as usize),
                        Animation::new(LAYER_WAVE),
                        move |key, progress| {
                            let local = ((progress - delay) / (1. - WAVE_SPREAD)).clamp(0., 1.);
                            key.opacity(0.35 + 0.65 * ease_out_quint()(local))
                        },
                    )
            });
        div()
            .id("keyboard")
            .relative()
            .flex_none()
            .rounded(px(KEY_RADIUS))
            .reachable(&theme)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if this.walk_keys(&event.keystroke, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .w(px(definition.width * unit))
            .h(px(definition.height * unit + KEY_DEPTH))
            .when(glow.effect != 0, |board| {
                let color = hsla(
                    f32::from(glow.hue) / 255.,
                    f32::from(glow.saturation) / 255.,
                    0.55,
                    0.10 + 0.25 * f32::from(glow.brightness) / 255.,
                );
                board
                    .child(halo(color, 0.02, 0.44))
                    .child(halo(color, 0.54, 0.44))
            })
            .children(keys)
            .into_any_element()
    }

    fn walk_keys(
        &mut self,
        keystroke: &Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if keystroke.modifiers.modified() {
            return false;
        }
        let selected = match self.slot {
            Some(Slot::Control { control, .. }) => Some(control),
            _ => None,
        };
        let direction = match keystroke.key.as_str() {
            "left" => Direction::Left,
            "right" => Direction::Right,
            "up" => Direction::Up,
            "down" => Direction::Down,
            "enter" => {
                if let (Some(slot), true) = (self.slot, self.placing.is_some()) {
                    self.press_key(slot, cx);
                } else if selected.is_some() {
                    window.focus(&self.search_focus, cx);
                }
                return selected.is_some();
            }
            _ => return false,
        };
        let Some(definition) = self.info.as_ref().map(|info| &info.definition) else {
            return false;
        };
        let target = match selected {
            Some(control) => definition.neighbor(control, direction),
            None => definition
                .placements
                .first()
                .map(|placement| placement.control),
        };
        if let Some(control) = target {
            let layer = self.layer;
            self.select(Slot::Control { layer, control }, cx);
        }
        true
    }

    pub fn base_code(&self, control: Control) -> Keycode {
        let slot = Slot::Control { layer: 0, control };
        let editor = self.editor.as_ref();
        editor
            .and_then(|editor| editor.code_at(slot))
            .unwrap_or_default()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn key(
        &self,
        index: usize,
        placement: Placement,
        code: Keycode,
        selected: bool,
        changed: bool,
        unit: f32,
        theme: Theme,
    ) -> gpui::Stateful<gpui::Div> {
        let is_encoder = matches!(placement.control, Control::Encoder { .. });
        let heat_color = match (self.heatmap, placement.control) {
            (true, Control::Key { row, col }) => {
                let h = self.stats.heat(row, col);
                if h > 0.0 {
                    // Cool blue (0.58) -> green -> amber -> hot red (0.0)
                    Some(hsla((1.0 - h) * 0.58, 0.78, 0.44, 1.0))
                } else {
                    None
                }
            }
            _ => None,
        };
        let face = KeyFace {
            top: if selected {
                theme.accent
            } else if let Some(heat) = heat_color {
                heat
            } else if is_modifier(code) || is_encoder {
                theme.key_modifier
            } else {
                theme.key
            },
            side: if selected {
                theme.accent.opacity(0.55)
            } else if let Some(heat) = heat_color {
                heat.opacity(0.6)
            } else {
                theme.key_side
            },
            shine: theme.key_shine,
            ring: changed.then_some(theme.changed),
        };
        let text = if selected || heat_color.is_some() {
            theme.on_accent
        } else if code.0 <= 1 {
            theme.muted.opacity(0.55)
        } else {
            theme.text
        };
        let label = if code.is_none() {
            String::new()
        } else {
            code.tap_label()
        };
        let hint = match placement.control {
            Control::Encoder {
                clockwise: true, ..
            } => Some("↻".to_string()),
            Control::Encoder { .. } => Some("↺".to_string()),
            Control::Key { .. } => code.hold_label(),
        };
        let (width, height) = (placement.width * unit, placement.height * unit);
        let accent = if selected {
            theme.on_accent
        } else {
            theme.accent
        };
        div()
            .id(("key", index))
            .absolute()
            .left(px(placement.center_x * unit - width / 2.))
            .top(px(placement.center_y * unit - height / 2.))
            .w(px(width))
            .h(px(height))
            .cursor_pointer()
            .hover(|style| style.opacity(0.8))
            .child(
                div()
                    .absolute()
                    .size_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .text_color(text)
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, _, window, _| {
                                paint_key(face, bounds, placement, unit, window)
                            },
                        )
                        .absolute()
                        .size_full(),
                    )
                    .child(
                        div()
                            .text_size(px(legend_size(&label)))
                            .line_height(px(17.))
                            .font_weight(FontWeight::MEDIUM)
                            .whitespace_nowrap()
                            .child(label),
                    )
                    .when_some(hint, |key, hint| {
                        key.child(
                            div()
                                .text_size(px(10.))
                                .line_height(px(12.))
                                .text_color(accent)
                                .child(hint),
                        )
                    })
                    .with_spring(
                        "lift",
                        SpringAnimation::new(SPRING).to(px(if selected { -5. } else { 0. })),
                        |key, offset| key.top(offset),
                    ),
            )
    }

    pub fn light_preview(&self, light: &Lighting, unit: f32) -> AnyElement {
        let Some(info) = &self.info else {
            return div().into_any_element();
        };
        let theme = self.theme;
        let (light, clock) = (*light, self.preview_clock);
        let (width, height) = (info.definition.width, info.definition.height);
        let placements = info.definition.placements.clone();
        canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                for (led, placement) in placements.iter().enumerate() {
                    let Control::Key { .. } = placement.control else {
                        continue;
                    };
                    let center = bounds.origin
                        + point(px(placement.center_x * unit), px(placement.center_y * unit));
                    let glow = simulate(&light, placement.center_x / width, led, clock);
                    let color = shade(glow.hue, glow.saturation, glow.brightness);
                    let layers = [
                        (-3., 6., theme.key_side),
                        (-3., 6., color),
                        (-8., 4., theme.key_modifier.opacity(0.82)),
                    ];
                    for (grow, radius, fill) in layers {
                        let size = (
                            placement.width * unit + grow,
                            placement.height * unit + grow,
                        );
                        paint_cap(
                            center,
                            size,
                            radius,
                            placement.rotation,
                            fill.into(),
                            window,
                        );
                    }
                }
            },
        )
        .w(px(width * unit))
        .h(px(height * unit))
        .into_any_element()
    }

    pub fn unlock_diagram(&self, keys: &[(u8, u8)], unit: f32) -> AnyElement {
        let Some(info) = &self.info else {
            return div().into_any_element();
        };
        let theme = self.theme;
        let placements: Vec<_> = info
            .definition
            .placements
            .iter()
            .map(|placement| {
                let held = matches!(placement.control, Control::Key { row, col } if keys.contains(&(row, col)));
                (*placement, held)
            })
            .collect();
        canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                for (placement, held) in placements {
                    let center = bounds.origin
                        + point(px(placement.center_x * unit), px(placement.center_y * unit));
                    let color = if held { theme.accent } else { theme.control };
                    let size = (placement.width * unit - 3., placement.height * unit - 3.);
                    paint_cap(center, size, 4., placement.rotation, color.into(), window);
                }
            },
        )
        .w(px(info.definition.width * unit))
        .h(px(info.definition.height * unit))
        .into_any_element()
    }
}

fn halo(color: Hsla, left: f32, width: f32) -> impl IntoElement {
    div()
        .absolute()
        .left(gpui::relative(left))
        .top(gpui::relative(0.15))
        .w(gpui::relative(width))
        .h(gpui::relative(0.6))
        .rounded(px(60.))
        .shadow(vec![gpui::BoxShadow {
            color,
            offset: point(px(0.), px(0.)),
            blur_radius: px(70.),
            spread_radius: px(10.),
            inset: false,
        }])
}
