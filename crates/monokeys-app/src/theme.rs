use gpui::{BoxShadow, Hsla, SpringConfig, WindowAppearance, hsla, point, px};

pub const SPRING: SpringConfig = SpringConfig::new(420.0, 32.0, 1.0);
pub const SPRING_SOFT: SpringConfig = SpringConfig::new(260.0, 26.0, 1.0);

#[derive(Clone, Copy)]
pub struct Theme {
    pub text: Hsla,
    pub muted: Hsla,
    pub content: Hsla,
    pub card: Hsla,
    pub control: Hsla,
    pub control_hover: Hsla,
    pub segment: Hsla,
    pub key_shine: Hsla,
    pub key: Hsla,
    pub key_side: Hsla,
    pub key_modifier: Hsla,
    pub border: Hsla,
    pub accent: Hsla,
    pub on_accent: Hsla,
    pub changed: Hsla,
    pub danger: Hsla,
    pub success: Hsla,
    pub scrim: Hsla,
    pub elevated: Hsla,
}

impl Theme {
    pub fn of(appearance: WindowAppearance) -> Self {
        match appearance {
            WindowAppearance::Dark | WindowAppearance::VibrantDark => Self::dark(),
            WindowAppearance::Light | WindowAppearance::VibrantLight => Self::light(),
        }
    }

    pub fn dark() -> Self {
        Self {
            text: hsla(0., 0., 0.96, 1.),
            muted: hsla(0.65, 0.05, 0.70, 1.),
            content: hsla(0.62, 0.10, 0.075, 0.76),
            card: hsla(0., 0., 1., 0.04),
            control: hsla(0., 0., 1., 0.07),
            control_hover: hsla(0., 0., 1., 0.14),
            segment: hsla(0., 0., 1., 0.17),
            key_shine: hsla(0., 0., 1., 0.13),
            key: hsla(0.62, 0.05, 0.24, 1.),
            key_side: hsla(0.62, 0.08, 0.05, 1.),
            key_modifier: hsla(0.62, 0.06, 0.165, 1.),
            border: hsla(0., 0., 1., 0.09),
            accent: hsla(0.586, 1., 0.58, 1.),
            on_accent: hsla(0., 0., 1., 1.),
            changed: hsla(0.09, 1., 0.60, 1.),
            danger: hsla(0.0, 0.95, 0.65, 1.),
            success: hsla(0.38, 0.65, 0.52, 1.),
            scrim: hsla(0., 0., 0., 0.45),
            elevated: hsla(0.65, 0.07, 0.17, 1.),
        }
    }

    pub fn light() -> Self {
        Self {
            text: hsla(0.65, 0.10, 0.12, 1.),
            muted: hsla(0.65, 0.04, 0.40, 1.),
            content: hsla(0.62, 0.20, 0.98, 0.84),
            card: hsla(0.65, 0.20, 0.30, 0.055),
            control: hsla(0.65, 0.15, 0.30, 0.09),
            control_hover: hsla(0.65, 0.15, 0.30, 0.16),
            segment: hsla(0., 0., 1., 1.),
            key_shine: hsla(0., 0., 1., 1.),
            key: hsla(0., 0., 1., 1.),
            key_side: hsla(0.62, 0.12, 0.80, 1.),
            key_modifier: hsla(0.62, 0.14, 0.92, 1.),
            border: hsla(0.65, 0.15, 0.20, 0.12),
            accent: hsla(0.586, 1., 0.46, 1.),
            on_accent: hsla(0., 0., 1., 1.),
            changed: hsla(0.07, 0.95, 0.47, 1.),
            danger: hsla(0.0, 0.80, 0.48, 1.),
            success: hsla(0.38, 0.75, 0.32, 1.),
            scrim: hsla(0., 0., 0., 0.22),
            elevated: hsla(0., 0., 1., 1.),
        }
    }

    pub fn floating_shadow(&self) -> Vec<BoxShadow> {
        vec![BoxShadow {
            color: hsla(0., 0., 0., 0.28),
            offset: point(px(0.), px(12.)),
            blur_radius: px(36.),
            spread_radius: px(-4.),
            inset: false,
        }]
    }
}
