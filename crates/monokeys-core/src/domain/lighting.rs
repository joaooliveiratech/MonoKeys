use super::snapshot::Lighting;
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Off,
    Solid,
    Breathing,
    RainbowMood,
    RainbowSwirl,
    Snake,
    Knight,
    Christmas,
    Gradient,
    RgbTest,
    Alternating,
    Twinkle,
}

const SPEEDS: [&str; 4] = ["Slow", "Medium", "Fast", "Fastest"];
const GRADIENT_SPANS: [f32; 5] = [1., 0.667, 0.5, 0.333, 0.25];
const TEST_COLORS: [(f32, f32, f32); 8] = [
    (0., 0., 0.),
    (0., 1., 1.),
    (0.333, 1., 1.),
    (0.167, 1., 1.),
    (0.667, 1., 1.),
    (0.833, 1., 1.),
    (0.5, 1., 1.),
    (0., 0., 1.),
];

pub const MOODS: [(&str, Lighting); 8] = [
    mood("Focus", 1, 24, 100, 70),
    mood("Night", 1, 0, 255, 30),
    mood("Sunset", 33, 235, 255, 110),
    mood("Ocean", 33, 122, 255, 110),
    mood("Forest", 2, 85, 255, 100),
    mood("Starry sky", 37, 160, 90, 120),
    mood("Rainbow", 9, 0, 255, 100),
    mood("Party", 13, 0, 255, 120),
];

const fn mood(
    title: &'static str,
    effect: u8,
    hue: u8,
    saturation: u8,
    brightness: u8,
) -> (&'static str, Lighting) {
    let light = Lighting {
        brightness,
        effect,
        speed: 0,
        hue,
        saturation,
    };
    (title, light)
}

impl Family {
    pub fn moves(self) -> bool {
        !matches!(self, Family::Off | Family::Solid | Family::Gradient)
    }

    pub const ALL: [Family; 12] = [
        Family::Off,
        Family::Solid,
        Family::Breathing,
        Family::RainbowMood,
        Family::RainbowSwirl,
        Family::Snake,
        Family::Knight,
        Family::Christmas,
        Family::Gradient,
        Family::RgbTest,
        Family::Alternating,
        Family::Twinkle,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Family::Off => "All Off",
            Family::Solid => "Solid Color",
            Family::Breathing => "Breathing",
            Family::RainbowMood => "Rainbow Mood",
            Family::RainbowSwirl => "Rainbow Swirl",
            Family::Snake => "Snake",
            Family::Knight => "Knight",
            Family::Christmas => "Christmas",
            Family::Gradient => "Gradient",
            Family::RgbTest => "RGB Test",
            Family::Alternating => "Alternating",
            Family::Twinkle => "Twinkle",
        }
    }

    pub fn first(self) -> u8 {
        match self {
            Family::Off => 0,
            Family::Solid => 1,
            Family::Breathing => 2,
            Family::RainbowMood => 6,
            Family::RainbowSwirl => 9,
            Family::Snake => 15,
            Family::Knight => 21,
            Family::Christmas => 24,
            Family::Gradient => 25,
            Family::RgbTest => 35,
            Family::Alternating => 36,
            Family::Twinkle => 37,
        }
    }

    pub fn variants(self) -> u8 {
        match self {
            Family::Breathing => 4,
            Family::RainbowMood | Family::Knight => 3,
            Family::RainbowSwirl | Family::Snake | Family::Twinkle => 6,
            Family::Gradient => 10,
            _ => 1,
        }
    }

    pub fn of(effect: u8) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|family| (family.first()..family.first() + family.variants()).contains(&effect))
    }

    pub fn uses_hue(self) -> bool {
        !matches!(
            self,
            Family::Off
                | Family::RainbowMood
                | Family::RainbowSwirl
                | Family::Christmas
                | Family::RgbTest
        )
    }

    pub fn uses_saturation(self) -> bool {
        !matches!(self, Family::Off | Family::RgbTest)
    }

    pub fn uses_brightness(self) -> bool {
        !matches!(self, Family::Off | Family::Breathing | Family::Christmas)
    }
}

pub fn effect_name(effect: u8) -> String {
    match Family::of(effect) {
        Some(family) if family.variants() > 1 => {
            format!("{} {}", family.title(), effect - family.first() + 1)
        }
        Some(family) => family.title().into(),
        None => format!("Effect {effect}"),
    }
}

pub fn effect_detail(effect: u8) -> String {
    let Some(family) = Family::of(effect) else {
        return String::new();
    };
    let variant = usize::from(effect - family.first());
    match family {
        Family::Breathing | Family::RainbowMood | Family::Knight => SPEEDS[variant].into(),
        Family::RainbowSwirl | Family::Snake => match variant % 2 {
            0 => SPEEDS[variant / 2].into(),
            _ => format!("{}, reversed", SPEEDS[variant / 2]),
        },
        Family::Gradient => {
            let percent = (GRADIENT_SPANS[variant / 2] * 100.).round();
            match variant % 2 {
                0 => format!("{percent}% of the color wheel"),
                _ => format!("{percent}% of the color wheel, reversed"),
            }
        }
        Family::Twinkle => match variant / 3 {
            0 => format!("{}, your color", SPEEDS[variant % 3]),
            _ => format!("{}, random colors", SPEEDS[variant % 3]),
        },
        _ => String::new(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glow {
    pub hue: f32,
    pub saturation: f32,
    pub brightness: f32,
}

fn scatter(seed: usize) -> f32 {
    ((seed as f32 + 1.) * 12.989).sin().abs() * 437.58 % 1.
}

pub fn simulate(light: &Lighting, position: f32, led: usize, seconds: f32) -> Glow {
    let base = Glow {
        hue: f32::from(light.hue) / 255.,
        saturation: f32::from(light.saturation) / 255.,
        brightness: f32::from(light.brightness) / 255.,
    };
    let Some(family) = Family::of(light.effect) else {
        return base;
    };
    let variant = usize::from(light.effect - family.first());
    let direction = if variant % 2 == 0 { 1. } else { -1. };
    let dimmed = |factor: f32| Glow {
        brightness: base.brightness * factor.clamp(0., 1.),
        ..base
    };
    match family {
        Family::Off => dimmed(0.),
        Family::Solid => base,
        Family::Breathing => Glow {
            brightness: 0.5 - 0.5 * (seconds / [7.7, 5.1, 2.6, 1.3][variant] * TAU).cos(),
            ..base
        },
        Family::RainbowMood => Glow {
            hue: (seconds / [30.7, 15.4, 7.7][variant]).fract(),
            ..base
        },
        Family::RainbowSwirl => Glow {
            hue: (position - direction * seconds / [25.6, 12.8, 5.1][variant / 2]).rem_euclid(1.),
            ..base
        },
        Family::Snake => {
            let head = (direction * seconds / [6., 3., 1.2][variant / 2]).rem_euclid(1.);
            let behind = (direction * (head - position)).rem_euclid(1.);
            dimmed(1. - behind / 0.18)
        }
        Family::Knight => {
            let sweep = (seconds / [7.6, 3.8, 1.9][variant]).fract();
            let center = 1. - (2. * sweep - 1.).abs();
            dimmed(if (position - center).abs() < 0.1 {
                1.
            } else {
                0.
            })
        }
        Family::Christmas => {
            let phase = 0.5 - 0.5 * (seconds / 1.3 * TAU).cos();
            let green = if (position * 16.) as usize % 2 == 0 {
                phase
            } else {
                1. - phase
            };
            Glow {
                hue: green.powi(3) / (green.powi(3) + (1. - green).powi(3)) / 3.,
                brightness: 1.,
                ..base
            }
        }
        Family::Gradient => Glow {
            hue: (base.hue + direction * position * GRADIENT_SPANS[variant / 2]).rem_euclid(1.),
            ..base
        },
        Family::RgbTest => {
            let (hue, saturation, on) = TEST_COLORS[seconds as usize % TEST_COLORS.len()];
            Glow {
                hue,
                saturation,
                brightness: base.brightness * on,
            }
        }
        Family::Alternating => {
            let left = (seconds * 2.) as usize % 2 == 1;
            dimmed(if (position < 0.5) == left { 1. } else { 0. })
        }
        Family::Twinkle => {
            let cycle = seconds / [6., 3., 1.][variant % 3] + scatter(led) * 4.;
            let pulse = (cycle.fract() * TAU).sin().max(0.);
            let glow = dimmed(pulse);
            if variant < 3 {
                glow
            } else {
                Glow {
                    hue: scatter(led * 7 + cycle as usize * 31),
                    ..glow
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRMWARE_BASE_MODES: [u8; 43] = [
        0, 1, 2, 2, 2, 2, 6, 6, 6, 9, 9, 9, 9, 9, 9, 15, 15, 15, 15, 15, 15, 21, 21, 21, 24, 25,
        25, 25, 25, 25, 25, 25, 25, 25, 25, 35, 36, 37, 37, 37, 37, 37, 37,
    ];

    #[test]
    fn families_match_the_mode_table_of_the_original_firmware() {
        for (effect, first) in FIRMWARE_BASE_MODES.iter().enumerate() {
            let family = Family::of(effect as u8).unwrap();
            assert_eq!(family.first(), *first, "effect {effect}");
        }
        assert_eq!(Family::of(43), None);
    }

    #[test]
    fn names_match_the_ones_in_via() {
        let expected = [
            (0, "All Off"),
            (1, "Solid Color"),
            (5, "Breathing 4"),
            (6, "Rainbow Mood 1"),
            (10, "Rainbow Swirl 2"),
            (20, "Snake 6"),
            (23, "Knight 3"),
            (24, "Christmas"),
            (34, "Gradient 10"),
            (35, "RGB Test"),
            (36, "Alternating"),
            (42, "Twinkle 6"),
            (99, "Effect 99"),
        ];
        for (effect, name) in expected {
            assert_eq!(effect_name(effect), name);
        }
    }

    #[test]
    fn details_explain_what_each_variant_changes() {
        assert_eq!(effect_detail(5), "Fastest");
        assert_eq!(effect_detail(10), "Slow, reversed");
        assert_eq!(effect_detail(28), "67% of the color wheel, reversed");
        assert_eq!(effect_detail(40), "Slow, random colors");
        assert_eq!(effect_detail(1), "");
    }

    #[test]
    fn every_effect_stays_in_range_over_time() {
        for effect in 0..=42 {
            let light = Lighting {
                effect,
                brightness: 200,
                hue: 250,
                saturation: 255,
                speed: 0,
            };
            for tick in 0..400 {
                for led in 0..12 {
                    let glow = simulate(&light, led as f32 / 12., led, tick as f32 * 0.09);
                    for value in [glow.hue, glow.saturation, glow.brightness] {
                        assert!((0. ..=1.).contains(&value), "effect {effect}: {glow:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn solid_color_shows_the_chosen_color_and_off_is_dark() {
        let mut light = Lighting {
            effect: 1,
            brightness: 255,
            hue: 51,
            saturation: 255,
            speed: 0,
        };
        let expected = Glow {
            hue: 0.2,
            saturation: 1.,
            brightness: 1.,
        };
        assert_eq!(simulate(&light, 0.3, 0, 9.), expected);
        light.effect = 0;
        assert_eq!(simulate(&light, 0.3, 0, 9.).brightness, 0.);
    }
}
