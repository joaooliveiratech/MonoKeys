use super::page;
use crate::i18n::t;
use crate::{
    app::{MAX_LOOKS, MonoKeys, Overlay},
    icons::Icon,
    navigation::Navigable,
    widgets::{
        ButtonKind, button, card, chip, heading, icon_button, labelled, section, slider, tab,
    },
};
use gpui::{
    AnyElement, Background, Bounds, Context, FontWeight, Hsla, canvas, div, fill, hsla,
    linear_color_stop, linear_gradient, point, prelude::*, px, size,
};
use monokeys_core::domain::{
    keycode::Keycode,
    lighting::{Family, MOODS, effect_detail, effect_name, simulate},
    snapshot::Lighting,
};

const HUE_SEGMENTS: usize = 12;
const PREVIEW_UNIT: f32 = 27.;
const TILE_COLUMNS: u16 = 6;
const TILE_LIGHTS: usize = 9;
const PRESETS: [(&str, u8, u8); 9] = [
    ("red", 0, 255),
    ("orange", 18, 255),
    ("yellow", 40, 255),
    ("green", 85, 255),
    ("cyan", 128, 255),
    ("blue", 165, 255),
    ("purple", 192, 255),
    ("pink", 225, 220),
    ("white", 0, 0),
];

const STILL_CLOCK: f32 = 2.4;
const LOOK_COLUMNS: u16 = 8;
const STRIP_HEIGHT: f32 = 22.;
const LIGHT_KEYS: [(&str, u16); 9] = [
    ("Turn on or off", 0x7820),
    ("Next effect", 0x7821),
    ("Previous effect", 0x7822),
    ("Next color", 0x7823),
    ("Previous color", 0x7824),
    ("Brighter", 0x7827),
    ("Dimmer", 0x7828),
    ("Faster", 0x7829),
    ("Slower", 0x782A),
];

fn light_strip(light: Lighting, seconds: f32, base: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let gap = px(3.);
            let width = (bounds.size.width - gap * (TILE_LIGHTS - 1) as f32) / TILE_LIGHTS as f32;
            for led in 0..TILE_LIGHTS {
                let position = (led as f32 + 0.5) / TILE_LIGHTS as f32;
                let glow = simulate(&light, position, led, seconds);
                let origin = bounds.origin + point((width + gap) * led as f32, px(0.));
                let area = Bounds::new(origin, size(width, bounds.size.height));
                for color in [base, shade(glow.hue, glow.saturation, glow.brightness)] {
                    window.paint_quad(fill(area, color).corner_radii(px(5.).min(width / 2.)));
                }
            }
        },
    )
    .w_full()
    .h(px(STRIP_HEIGHT))
}

pub fn shade(hue: f32, saturation: f32, brightness: f32) -> Hsla {
    let lightness = 1. - saturation / 2.;
    hsla(hue, saturation, lightness, brightness)
}

fn fade(from: Hsla, to: Hsla) -> Background {
    linear_gradient(90., linear_color_stop(from, 0.), linear_color_stop(to, 1.))
}

const LIGHT_STEP: f32 = 5. / 255.;

fn byte(value: f32) -> u8 {
    (value * 255.).round() as u8
}

fn percent(value: f32) -> String {
    format!("{}%", (value * 100.).round())
}

impl MonoKeys {
    pub fn choose_family(&mut self, family: Family, cx: &mut Context<Self>) {
        self.set_lighting(
            |light| {
                if Family::of(light.effect) != Some(family) {
                    light.effect = family.first();
                }
            },
            cx,
        );
    }

    fn light_slider(
        &self,
        id: &'static str,
        value: f32,
        fills: Vec<Background>,
        change: impl Fn(&mut Lighting, u8) + 'static,
        cx: &Context<Self>,
    ) -> AnyElement {
        let view = cx.entity();
        slider(
            &self.theme,
            id,
            value,
            LIGHT_STEP,
            fills,
            move |value, _, cx| {
                view.update(cx, |this, cx| {
                    this.set_lighting(|light| change(light, byte(value)), cx)
                })
            },
        )
        .into_any_element()
    }

    pub fn lighting_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let light = self
            .editor
            .as_ref()
            .map(|editor| editor.draft().lighting)
            .unwrap_or_default();
        page()
            .id("lighting")
            .scrolls_to_focus("lighting")
            .child(heading(
                &theme,
                "Lighting",
                "Changes show on the keyboard right away. Apply to keep them",
            ))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .gap_4()
                    .child(self.preview_card(&light))
                    .child(self.color_card(&light, cx)),
            )
            .child(self.looks_card(&light, cx))
            .child(self.effects_card(&light, cx))
            .child(self.light_keys_card(cx))
            .into_any_element()
    }

    fn preview_card(&self, light: &Lighting) -> AnyElement {
        let detail = effect_detail(light.effect);
        card(&self.theme)
            .flex_none()
            .flex()
            .flex_col()
            .justify_between()
            .gap_4()
            .child(self.light_preview(light, PREVIEW_UNIT))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(17.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t(effect_name(light.effect))),
                    )
                    .child(div().text_color(self.theme.muted).child(t(detail))),
            )
            .into_any_element()
    }

    fn color_card(&self, light: &Lighting, cx: &Context<Self>) -> AnyElement {
        let theme = self.theme;
        let (hue, saturation, brightness) = (
            f32::from(light.hue) / 255.,
            f32::from(light.saturation) / 255.,
            (f32::from(light.brightness) / f32::from(self.light_limit)).min(1.),
        );
        let limit = self.light_limit;
        let (uses_hue, uses_saturation, uses_brightness) =
            Family::of(light.effect).map_or((true, true, true), |family| {
                (
                    family.uses_hue(),
                    family.uses_saturation(),
                    family.uses_brightness(),
                )
            });
        let note = match (light.effect, uses_hue, uses_brightness) {
            (0, ..) => Some("The lights are off. Pick an effect below."),
            (_, false, _) => Some("This effect picks its own colors."),
            (_, true, false) => Some("This effect controls the brightness."),
            _ => None,
        };
        let rainbow = (0..HUE_SEGMENTS)
            .map(|segment| {
                let at = |step: usize| hsla(step as f32 / HUE_SEGMENTS as f32, 1., 0.5, 1.);
                fade(at(segment), at(segment + 1))
            })
            .collect();
        let swatches = PRESETS.map(|(name, preset_hue, preset_saturation)| {
            let active = (light.hue, light.saturation) == (preset_hue, preset_saturation);
            div()
                .id(name)
                .size(px(30.))
                .p(px(3.))
                .rounded_full()
                .border_2()
                .border_color(if active {
                    theme.text
                } else {
                    gpui::transparent_black()
                })
                .cursor_pointer()
                .hover(|style| style.opacity(0.8))
                .reachable(&theme)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.set_lighting(
                        |light| {
                            light.hue = preset_hue;
                            light.saturation = preset_saturation;
                        },
                        cx,
                    )
                }))
                .child(
                    div()
                        .size_full()
                        .rounded_full()
                        .border_1()
                        .border_color(theme.border)
                        .bg(shade(
                            f32::from(preset_hue) / 255.,
                            f32::from(preset_saturation) / 255.,
                            1.,
                        )),
                )
        });
        card(&theme)
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .justify_center()
            .gap_4()
            .when(uses_hue, |card| {
                card.child(div().flex().flex_wrap().gap_1().children(swatches))
                    .child(labelled(
                        &theme,
                        "Hue",
                        format!("{}°", (hue * 360.).round()),
                        self.light_slider(
                            "hue",
                            hue,
                            rainbow,
                            |light, value| light.hue = value,
                            cx,
                        ),
                    ))
            })
            .when(uses_saturation, |card| {
                let target = if uses_hue { hue } else { 0.6 };
                card.child(labelled(
                    &theme,
                    "Saturation",
                    percent(saturation),
                    self.light_slider(
                        "saturation",
                        saturation,
                        vec![fade(gpui::white(), shade(target, 1., 1.))],
                        |light, value| light.saturation = value,
                        cx,
                    ),
                ))
            })
            .when(uses_brightness, |card| {
                let full = if uses_hue {
                    shade(hue, saturation, 1.)
                } else {
                    gpui::white()
                };
                card.child(labelled(
                    &theme,
                    "Brightness",
                    percent(brightness),
                    self.light_slider(
                        "brightness",
                        brightness,
                        vec![fade(hsla(0., 0., 0.08, 1.), full)],
                        move |light, value| {
                            light.brightness =
                                (f32::from(value) / 255. * f32::from(limit)).round() as u8
                        },
                        cx,
                    ),
                ))
            })
            .children(note.map(|note| div().text_color(theme.muted).child(t(note))))
            .into_any_element()
    }

    fn looks_card(&self, light: &Lighting, cx: &Context<Self>) -> AnyElement {
        let theme = self.theme;
        let same = |look: &Lighting| {
            (look.effect, look.hue, look.saturation) == (light.effect, light.hue, light.saturation)
        };
        let moods = MOODS
            .iter()
            .enumerate()
            .map(|(index, (title, look))| (("mood", index), t(*title), *look, None));
        let saved = self.looks.iter().enumerate().map(|(index, look)| {
            let title = t(format!("My look {}", index + 1));
            (("look", index), title, *look, Some(index))
        });
        let tiles = moods.chain(saved).map(|(id, title, look, own)| {
            let active = same(&look);
            div()
                .id(id)
                .group(title.clone())
                .relative()
                .p(px(10.))
                .flex()
                .flex_col()
                .gap_2()
                .rounded(px(14.))
                .border_2()
                .border_color(if active {
                    theme.accent
                } else {
                    gpui::transparent_black()
                })
                .bg(theme.control)
                .cursor_pointer()
                .hover(move |style| style.bg(theme.control_hover))
                .reachable(&theme)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.set_lighting(
                        |light| {
                            *light = Lighting {
                                speed: light.speed,
                                ..look
                            }
                        },
                        cx,
                    )
                }))
                .child(light_strip(
                    Lighting {
                        brightness: look.brightness.saturating_mul(2).max(150),
                        ..look
                    },
                    STILL_CLOCK,
                    theme.control,
                ))
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .truncate()
                        .child(title.clone()),
                )
                .when_some(own, |tile, index| {
                    tile.child(
                        div()
                            .absolute()
                            .right(px(4.))
                            .bottom(px(3.))
                            .invisible()
                            .group_hover(title, |style| style.visible())
                            .child(icon_button(
                                &theme,
                                ("remove-look", index),
                                Icon::Trash,
                                theme.danger,
                                cx.listener(move |this, _, _, cx| {
                                    this.overlay = Some(Overlay::RemoveLook(index));
                                    cx.notify();
                                }),
                            )),
                    )
                })
        });
        let can_save = self.looks.len() < MAX_LOOKS
            && !self.looks.iter().any(same)
            && !MOODS.iter().any(|(_, look)| same(look));
        card(&theme)
            .flex_none()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .h(px(32.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(section(&theme, "Ready-made looks"))
                    .when(can_save, |header| {
                        header.child(button(
                            &theme,
                            "save-look",
                            Some(Icon::Heart),
                            "Save this look",
                            ButtonKind::Plain,
                            cx.listener(|this, _, _, cx| this.save_look(cx)),
                        ))
                    }),
            )
            .child(div().grid().grid_cols(LOOK_COLUMNS).gap_2().children(tiles))
            .into_any_element()
    }

    fn light_keys_card(&self, cx: &Context<Self>) -> AnyElement {
        let theme = self.theme;
        let keys = LIGHT_KEYS.map(|(title, code)| {
            chip(
                &theme,
                title,
                None,
                title,
                false,
                cx.listener(move |this, _, _, cx| this.start_placing(Keycode(code), cx)),
            )
        });
        card(&theme)
            .flex_none()
            .flex()
            .flex_col()
            .gap_3()
            .child(section(&theme, "Control the lights from the keyboard"))
            .child(
                div()
                    .text_color(theme.muted)
                    .child(t("Choose an action, then click the key that will do it.")),
            )
            .child(div().flex().flex_wrap().gap_2().children(keys))
            .into_any_element()
    }

    fn effects_card(&self, light: &Lighting, cx: &Context<Self>) -> AnyElement {
        let theme = self.theme;
        let current = Family::of(light.effect);
        let clock = self.preview_clock;
        let tiles = Family::ALL.map(|family| {
            let active = current == Some(family);
            let sample = Lighting {
                effect: if active { light.effect } else { family.first() },
                brightness: 255,
                saturation: if family.uses_hue() {
                    light.saturation
                } else {
                    255
                },
                ..*light
            };
            let lively = active || self.hovered_effect == Some(family);
            let seconds = if lively {
                clock + STILL_CLOCK
            } else {
                STILL_CLOCK
            };
            div()
                .id(family.title())
                .p_3()
                .flex()
                .flex_col()
                .gap(px(10.))
                .rounded(px(14.))
                .border_2()
                .border_color(if active {
                    theme.accent
                } else {
                    gpui::transparent_black()
                })
                .bg(theme.control)
                .cursor_pointer()
                .when(!active, |tile| {
                    tile.hover(move |style| style.bg(theme.control_hover))
                })
                .reachable(&theme)
                .on_click(cx.listener(move |this, _, _, cx| this.choose_family(family, cx)))
                .on_hover(cx.listener(move |this, inside: &bool, _, cx| {
                    if *inside {
                        this.hovered_effect = Some(family);
                    } else if this.hovered_effect == Some(family) {
                        this.hovered_effect = None;
                    }
                    cx.notify();
                }))
                .child(light_strip(sample, seconds, theme.control))
                .child(
                    div()
                        .text_size(px(12.5))
                        .font_weight(if active {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .truncate()
                        .child(t(family.title())),
                )
        });
        let variants = current
            .filter(|family| family.variants() > 1)
            .map(|family| {
                let tabs = (family.first()..family.first() + family.variants()).map(|effect| {
                    let detail = effect_detail(effect);
                    tab(
                        &theme,
                        ("variant", effect as usize),
                        if detail.is_empty() {
                            effect_name(effect)
                        } else {
                            detail
                        },
                        effect == light.effect,
                        cx.listener(move |this, _, _, cx| {
                            this.set_lighting(|light| light.effect = effect, cx)
                        }),
                    )
                });
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .child(section(&theme, "Variation").mr_2())
                    .children(tabs)
            });
        card(&theme)
            .flex_none()
            .flex()
            .flex_col()
            .gap_4()
            .child(section(&theme, "Effects"))
            .child(div().grid().grid_cols(TILE_COLUMNS).gap_3().children(tiles))
            .children(variants)
            .into_any_element()
    }
}
