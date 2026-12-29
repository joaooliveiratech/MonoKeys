use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Keycode(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    Basic,
    Symbols,
    Navigation,
    Modifiers,
    Layers,
    Media,
    Mouse,
    Lighting,
    Macros,
    TapDance,
}

impl Category {
    pub const ALL: [Category; 10] = [
        Category::Basic,
        Category::Symbols,
        Category::Navigation,
        Category::Modifiers,
        Category::Layers,
        Category::Media,
        Category::Mouse,
        Category::Lighting,
        Category::Macros,
        Category::TapDance,
    ];

    pub const WITHOUT_OWN_PAGE: [Category; 7] = [
        Category::Basic,
        Category::Symbols,
        Category::Navigation,
        Category::Modifiers,
        Category::Layers,
        Category::Media,
        Category::Mouse,
    ];

    pub fn detail(self) -> &'static str {
        match self {
            Category::Basic => "▽ uses the key of the layer below. None does nothing",
            Category::Modifiers => {
                "OS applies only to the next key. CapsWrd writes one word in capitals"
            }
            Category::Layers => {
                "MO: while held. TG: on or off. TO: goes to it. OSL: only the next key. DF: base layer"
            }
            _ => "",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Category::Basic => "Basic",
            Category::Symbols => "Symbols",
            Category::Navigation => "Navigation",
            Category::Modifiers => "Modifiers",
            Category::Layers => "Layers",
            Category::Media => "Media",
            Category::Mouse => "Mouse",
            Category::Lighting => "Lighting",
            Category::Macros => "Macros",
            Category::TapDance => "Tap Dance",
        }
    }
}

const MOD_CONTROL: u16 = 0x01;
const MOD_SHIFT: u16 = 0x02;
const MOD_OPTION: u16 = 0x04;
const MOD_COMMAND: u16 = 0x08;

const NAMED: &[(u16, &str)] = &[
    (0x0000, "None"),
    (0x0001, "▽"),
    (0x0028, "Return"),
    (0x0029, "Esc"),
    (0x002A, "⌫"),
    (0x002B, "Tab"),
    (0x002C, "Space"),
    (0x002D, "-"),
    (0x002E, "="),
    (0x002F, "["),
    (0x0030, "]"),
    (0x0031, "\\"),
    (0x0032, "#~"),
    (0x0033, ";"),
    (0x0034, "'"),
    (0x0035, "`"),
    (0x0036, ","),
    (0x0037, "."),
    (0x0038, "/"),
    (0x0039, "Caps"),
    (0x0046, "PrtSc"),
    (0x0047, "ScrLk"),
    (0x0048, "Pause"),
    (0x0049, "Ins"),
    (0x004A, "Home"),
    (0x004B, "PgUp"),
    (0x004C, "Del"),
    (0x004D, "End"),
    (0x004E, "PgDn"),
    (0x004F, "→"),
    (0x0050, "←"),
    (0x0051, "↓"),
    (0x0052, "↑"),
    (0x0053, "NumLk"),
    (0x0054, "KP /"),
    (0x0055, "KP *"),
    (0x0056, "KP -"),
    (0x0057, "KP +"),
    (0x0058, "KP ⏎"),
    (0x0063, "KP ."),
    (0x0064, "ISO \\"),
    (0x0065, "Menu"),
    (0x0066, "Power"),
    (0x0067, "KP ="),
    (0x007A, "Undo"),
    (0x007B, "Cut"),
    (0x007C, "Copy"),
    (0x007D, "Paste"),
    (0x007E, "Find"),
    (0x0087, "ABNT /"),
    (0x00A5, "Power"),
    (0x00A6, "Sleep"),
    (0x00A7, "Wake"),
    (0x00A8, "Mute"),
    (0x00A9, "Vol +"),
    (0x00AA, "Vol -"),
    (0x00AB, "Next"),
    (0x00AC, "Prev"),
    (0x00AD, "Stop"),
    (0x00AE, "Play"),
    (0x00B0, "Eject"),
    (0x00B1, "Mail"),
    (0x00B2, "Calc"),
    (0x00B4, "Search"),
    (0x00B6, "Back"),
    (0x00B7, "Forward"),
    (0x00BB, "FFwd"),
    (0x00BC, "Rewind"),
    (0x00BD, "Bright +"),
    (0x00BE, "Bright -"),
    (0x00C1, "Mission"),
    (0x00C2, "Launch"),
    (0x00CD, "Ms ↑"),
    (0x00CE, "Ms ↓"),
    (0x00CF, "Ms ←"),
    (0x00D0, "Ms →"),
    (0x00D1, "Click L"),
    (0x00D2, "Click R"),
    (0x00D3, "Click M"),
    (0x00D4, "Btn 4"),
    (0x00D5, "Btn 5"),
    (0x00D9, "Wh ↑"),
    (0x00DA, "Wh ↓"),
    (0x00DB, "Wh ←"),
    (0x00DC, "Wh →"),
    (0x00E0, "L ⌃"),
    (0x00E1, "L ⇧"),
    (0x00E2, "L ⌥"),
    (0x00E3, "L ⌘"),
    (0x00E4, "R ⌃"),
    (0x00E5, "R ⇧"),
    (0x00E6, "R ⌥"),
    (0x00E7, "R ⌘"),
    (0x7820, "RGB"),
    (0x7821, "RGB →"),
    (0x7822, "RGB ←"),
    (0x7823, "Hue +"),
    (0x7824, "Hue -"),
    (0x7825, "Sat +"),
    (0x7826, "Sat -"),
    (0x7827, "Light +"),
    (0x7828, "Light -"),
    (0x7829, "Speed +"),
    (0x782A, "Speed -"),
    (0x7C00, "Boot"),
    (0x7C01, "Reboot"),
    (0x7C16, "Esc `"),
    (0x7C73, "CapsWrd"),
    (0x7C77, "Lower"),
    (0x7C78, "Raise"),
    (0x7C79, "Repeat"),
    (0x7C7A, "AltRep"),
    (0x7C7B, "LayLock"),
];

const SPOKEN: &[(u16, &str)] = &[
    (0x0001, "transparent"),
    (0x0028, "enter"),
    (0x0029, "escape"),
    (0x002A, "backspace delete"),
    (0x002C, "bar"),
    (0x002D, "minus dash hyphen"),
    (0x002E, "equal"),
    (0x0033, "semicolon"),
    (0x0034, "quote"),
    (0x0035, "backtick grave"),
    (0x0036, "comma"),
    (0x0037, "period dot"),
    (0x0038, "slash"),
    (0x0039, "capslock"),
    (0x0046, "print screen"),
    (0x004B, "page up"),
    (0x004C, "delete forward"),
    (0x004E, "page down"),
    (0x004F, "right arrow"),
    (0x0050, "left arrow"),
    (0x0051, "down arrow"),
    (0x0052, "up arrow"),
    (0x00A9, "volume up"),
    (0x00AA, "volume down"),
    (0x00BD, "brightness up"),
    (0x00BE, "brightness down"),
    (0x00E0, "left control ctrl"),
    (0x00E1, "left shift"),
    (0x00E2, "left option alt"),
    (0x00E3, "left command cmd"),
    (0x00E4, "right control ctrl"),
    (0x00E5, "right shift"),
    (0x00E6, "right option alt"),
    (0x00E7, "right command cmd"),
    (0x022D, "underscore"),
    (0x7C73, "caps word"),
];

const SHIFTED: &[(u16, &str)] = &[
    (0x1E, "!"),
    (0x1F, "@"),
    (0x20, "#"),
    (0x21, "$"),
    (0x22, "%"),
    (0x23, "^"),
    (0x24, "&"),
    (0x25, "*"),
    (0x26, "("),
    (0x27, ")"),
    (0x2D, "_"),
    (0x2E, "+"),
    (0x2F, "{"),
    (0x30, "}"),
    (0x31, "|"),
    (0x33, ":"),
    (0x34, "\""),
    (0x35, "~"),
    (0x36, "<"),
    (0x37, ">"),
    (0x38, "?"),
];

fn modifier_symbols(mods: u16) -> String {
    [
        (MOD_CONTROL, '⌃'),
        (MOD_OPTION, '⌥'),
        (MOD_SHIFT, '⇧'),
        (MOD_COMMAND, '⌘'),
    ]
    .iter()
    .filter(|(bit, _)| mods & bit != 0)
    .map(|(_, symbol)| *symbol)
    .collect()
}

fn basic_label(code: u16) -> String {
    match code {
        0x04..=0x1D => char::from(b'A' + (code - 0x04) as u8).to_string(),
        0x1E..=0x26 => (code - 0x1D).to_string(),
        0x27 => "0".into(),
        0x3A..=0x45 => format!("F{}", code - 0x39),
        0x59..=0x61 => format!("KP {}", code - 0x58),
        0x62 => "KP 0".into(),
        0x68..=0x73 => format!("F{}", code - 0x5B),
        _ => NAMED
            .iter()
            .find(|(value, _)| *value == code)
            .map(|(_, name)| (*name).to_string())
            .unwrap_or_else(|| format!("0x{code:04X}")),
    }
}

impl Keycode {
    pub const NONE: Keycode = Keycode(0x0000);
    pub const TRANSPARENT: Keycode = Keycode(0x0001);
    pub const BOOTLOADER: Keycode = Keycode(0x7C00);

    pub fn macro_slot(index: u8) -> Self {
        Keycode(0x7700 | u16::from(index))
    }

    pub fn tap_dance(index: u8) -> Self {
        Keycode(0x5700 | u16::from(index))
    }

    pub fn momentary(layer: u8) -> Self {
        Keycode(0x5220 | u16::from(layer & 0x1F))
    }

    pub fn toggle_layer(layer: u8) -> Self {
        Keycode(0x5260 | u16::from(layer & 0x1F))
    }

    pub fn to_layer(layer: u8) -> Self {
        Keycode(0x5200 | u16::from(layer & 0x1F))
    }

    pub fn default_layer(layer: u8) -> Self {
        Keycode(0x5240 | u16::from(layer & 0x1F))
    }

    pub fn one_shot_layer(layer: u8) -> Self {
        Keycode(0x5280 | u16::from(layer & 0x1F))
    }

    pub fn layer_tap(self, layer: u8) -> Option<Self> {
        (self.0 <= 0xFF).then_some(Keycode(0x4000 | (u16::from(layer & 0xF) << 8) | self.0))
    }

    pub fn mod_tap(self, mods: u8) -> Option<Self> {
        (self.0 <= 0xFF).then_some(Keycode(0x2000 | (u16::from(mods & 0x1F) << 8) | self.0))
    }

    pub fn with_mods(self, mods: u8) -> Option<Self> {
        (self.0 <= 0xFF).then_some(Keycode((u16::from(mods & 0x1F) << 8) | self.0))
    }

    pub fn map_layer(self, map: impl Fn(u8) -> Option<u8>) -> Self {
        let (shift, mask) = match self.0 {
            0x4000..=0x4FFF => (8, 0x0F),
            0x5000..=0x51FF => (5, 0x0F),
            0x5200..=0x529F | 0x52C0..=0x52FF => (0, 0x1F),
            _ => return self,
        };
        match map(((self.0 >> shift) & mask) as u8) {
            Some(layer) => Keycode(self.0 & !(mask << shift) | (u16::from(layer) & mask) << shift),
            None if shift == 8 => Keycode(self.0 & 0xFF),
            None => Self::NONE,
        }
    }

    pub fn is_none(self) -> bool {
        self == Self::NONE
    }

    pub fn tap_label(self) -> String {
        match self.0 {
            0x0100..=0x1FFF => {
                let mods = self.0 >> 8;
                let base = self.0 & 0xFF;
                if mods & 0x0F == MOD_SHIFT
                    && let Some((_, symbol)) = SHIFTED.iter().find(|(code, _)| *code == base)
                {
                    return (*symbol).to_string();
                }
                if base == 0 {
                    modifier_symbols(mods)
                } else {
                    format!("{}{}", modifier_symbols(mods), basic_label(base))
                }
            }
            0x2000..=0x4FFF => basic_label(self.0 & 0xFF),
            0x5200..=0x521F => format!("TO {}", self.0 & 0x1F),
            0x5220..=0x523F => format!("MO {}", self.0 & 0x1F),
            0x5240..=0x525F => format!("DF {}", self.0 & 0x1F),
            0x5260..=0x527F => format!("TG {}", self.0 & 0x1F),
            0x5280..=0x529F => format!("OSL {}", self.0 & 0x1F),
            0x52A0..=0x52BF => format!("OS {}", modifier_symbols(self.0 & 0x0F)),
            0x52C0..=0x52DF => format!("TT {}", self.0 & 0x1F),
            0x5700..=0x57FF => format!("TD {}", self.0 & 0xFF),
            0x7700..=0x777F => format!("M{}", self.0 & 0x7F),
            code => basic_label(code),
        }
    }

    pub fn matches(self, query: &str) -> bool {
        self.tap_label().to_lowercase().contains(query)
            || SPOKEN
                .iter()
                .any(|(code, words)| *code == self.0 && words.contains(query))
    }

    pub fn hold_label(self) -> Option<String> {
        match self.0 {
            0x2000..=0x3FFF => Some(modifier_symbols((self.0 >> 8) & 0x0F)),
            0x4000..=0x4FFF => Some(format!("L{}", (self.0 >> 8) & 0x0F)),
            _ => None,
        }
    }

    pub fn description(self) -> String {
        match self.hold_label() {
            Some(hold) => format!("{} · hold {}", self.tap_label(), hold),
            None => self.tap_label(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CatalogLimits {
    pub layers: u8,
    pub macros: u8,
    pub tap_dances: u8,
}

pub fn catalog(category: Category, limits: &CatalogLimits) -> Vec<Keycode> {
    let codes = |ranges: &[std::ops::RangeInclusive<u16>]| {
        ranges
            .iter()
            .flat_map(|range| range.clone())
            .map(Keycode)
            .collect::<Vec<_>>()
    };
    match category {
        Category::Basic => codes(&[
            0x04..=0x27,
            0x28..=0x2C,
            0x39..=0x39,
            0x3A..=0x45,
            0x68..=0x73,
            0x00..=0x01,
        ]),
        Category::Symbols => {
            let mut list = codes(&[0x2D..=0x31, 0x33..=0x38, 0x64..=0x64, 0x87..=0x87]);
            list.extend(SHIFTED.iter().map(|(code, _)| Keycode(0x0200 | code)));
            list.extend(codes(&[0x54..=0x63, 0x67..=0x67]));
            list
        }
        Category::Navigation => codes(&[
            0x4F..=0x52,
            0x4A..=0x4E,
            0x49..=0x49,
            0x46..=0x48,
            0x65..=0x65,
            0x7A..=0x7E,
        ]),
        Category::Modifiers => {
            let mut list = (0xE0..=0xE7).map(Keycode).collect::<Vec<_>>();
            list.extend([0x0F00, 0x0700].map(Keycode));
            list.extend((0..4).map(|bit| Keycode(0x52A0 | (1 << bit))));
            list.extend([0x7C73, 0x7C16].map(Keycode));
            list
        }
        Category::Layers => (0..limits.layers)
            .map(Keycode::momentary)
            .chain((0..limits.layers).map(Keycode::toggle_layer))
            .chain((0..limits.layers).map(Keycode::to_layer))
            .chain((0..limits.layers).map(Keycode::one_shot_layer))
            .chain((0..limits.layers).map(Keycode::default_layer))
            .chain([0x7C77, 0x7C78].map(Keycode))
            .collect(),
        Category::Media => codes(&[
            0xA8..=0xAE,
            0xB0..=0xB2,
            0xB4..=0xB4,
            0xB6..=0xB7,
            0xBB..=0xBE,
            0xC1..=0xC2,
            0xA5..=0xA7,
        ])
        .into_iter()
        .filter(|code| code.0 != 0xB3)
        .collect(),
        Category::Mouse => codes(&[0xCD..=0xD5, 0xD9..=0xDC]),
        Category::Lighting => (0x7820..=0x782A).map(Keycode).collect(),
        Category::Macros => (0..limits.macros).map(Keycode::macro_slot).collect(),
        Category::TapDance => (0..limits.tap_dances).map(Keycode::tap_dance).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removing_a_layer_renumbers_the_codes_that_open_layers() {
        let after = |code: u16| {
            let map = |layer: u8| match layer {
                0..=4 => Some(layer),
                5 => None,
                _ => Some(layer - 1),
            };
            Keycode(code).map_layer(map).0
        };
        for (code, expected) in [
            (0x5224, 0x5224),
            (0x5225, 0x0000),
            (0x5226, 0x5225),
            (0x5206, 0x5205),
            (0x5246, 0x5245),
            (0x5266, 0x5265),
            (0x5286, 0x5285),
            (0x52C6, 0x52C5),
            (0x52E6, 0x52E5),
            (0x442C, 0x442C),
            (0x452C, 0x002C),
            (0x462C, 0x452C),
            (0x50A2, 0x0000),
            (0x50C2, 0x50A2),
            (0x52A6, 0x52A6),
            (0x2604, 0x2604),
            (0x0006, 0x0006),
        ] {
            assert_eq!(after(code), expected, "{code:#06x}");
        }
    }

    #[test]
    fn labels_follow_the_qmk_ranges() {
        let expected = [
            (0x0004, "A"),
            (0x001D, "Z"),
            (0x001E, "1"),
            (0x0027, "0"),
            (0x003A, "F1"),
            (0x0068, "F13"),
            (0x0059, "KP 1"),
            (0x021E, "!"),
            (0x0806, "⌘C"),
            (0x5221, "MO 1"),
            (0x5702, "TD 2"),
            (0x770F, "M15"),
            (0xABCD, "0xABCD"),
        ];
        for (code, label) in expected {
            assert_eq!(Keycode(code).tap_label(), label, "keycode {code:#06x}");
        }
    }

    #[test]
    fn keys_are_found_by_the_name_people_say() {
        assert!(Keycode(0x2A).matches("backsp"));
        assert!(Keycode(0xA9).matches("volume"));
        assert!(Keycode(0x14).matches("q"));
        assert!(!Keycode(0x14).matches("volume"));
    }

    #[test]
    fn hold_behaviour_is_split_from_the_tap() {
        let layer_tap = Keycode(0x2C).layer_tap(2).unwrap();
        assert_eq!(layer_tap, Keycode(0x422C));
        assert_eq!(layer_tap.tap_label(), "Space");
        assert_eq!(layer_tap.hold_label().as_deref(), Some("L2"));

        let mod_tap = Keycode(0x04).mod_tap(0x02).unwrap();
        assert_eq!(mod_tap, Keycode(0x2204));
        assert_eq!(mod_tap.hold_label().as_deref(), Some("⇧"));
    }

    #[test]
    fn only_basic_keys_accept_a_hold() {
        assert_eq!(Keycode(0x5221).layer_tap(1), None);
        assert_eq!(Keycode(0x5221).mod_tap(1), None);
        assert_eq!(Keycode(0x5221).with_mods(1), None);
    }

    #[test]
    fn catalog_never_offers_the_bootloader_or_an_unnamed_key() {
        let limits = CatalogLimits {
            layers: 4,
            macros: 16,
            tap_dances: 32,
        };
        for category in Category::ALL {
            for code in catalog(category, &limits) {
                assert_ne!(code, Keycode::BOOTLOADER);
                assert!(!code.tap_label().starts_with("0x"), "{code:?} has no name");
            }
        }
        assert_eq!(catalog(Category::Macros, &limits).len(), 16);
    }
}
