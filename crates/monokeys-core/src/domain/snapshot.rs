use super::{
    keycode::Keycode,
    macros::{Macro, MacroAction},
};
use serde::{Deserialize, Serialize};
use std::{cmp::Ordering, collections::BTreeMap};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TapDance {
    pub on_tap: Keycode,
    pub on_hold: Keycode,
    pub on_double_tap: Keycode,
    pub on_tap_hold: Keycode,
    pub tapping_term: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Combo {
    pub inputs: [Keycode; 4],
    pub output: Keycode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyOverride {
    pub trigger: Keycode,
    pub replacement: Keycode,
    pub layers: u16,
    pub trigger_mods: u8,
    pub negative_mod_mask: u8,
    pub suppressed_mods: u8,
    pub options: u8,
}

impl Default for KeyOverride {
    fn default() -> Self {
        Self {
            trigger: Keycode::NONE,
            replacement: Keycode::NONE,
            layers: 0xFFFF,
            trigger_mods: 0,
            negative_mod_mask: 0,
            suppressed_mods: 0,
            options: 0x07, // active on trigger down, activation_required_mod_down, activation_negative_mod_up
        }
    }
}

impl KeyOverride {
    pub const ENABLED: u8 = 0x80;

    pub fn is_enabled(&self) -> bool {
        self.options & Self::ENABLED != 0
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        if enabled {
            self.options |= Self::ENABLED;
        } else {
            self.options &= !Self::ENABLED;
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lighting {
    pub brightness: u8,
    pub effect: u8,
    pub speed: u8,
    pub hue: u8,
    pub saturation: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingGroup {
    Holds,
    Typing,
    Mouse,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettingSpec {
    pub id: u16,
    pub group: SettingGroup,
    pub title: &'static str,
    pub detail: &'static str,
    pub kind: SettingKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingKind {
    Milliseconds { step: u16, max: u16 },
    Number { step: u16, max: u16 },
    Toggle,
}

impl SettingKind {
    pub fn width(self) -> usize {
        match self {
            SettingKind::Milliseconds { .. } | SettingKind::Number { .. } => 2,
            SettingKind::Toggle => 1,
        }
    }
}

const fn setting(
    id: u16,
    group: SettingGroup,
    title: &'static str,
    detail: &'static str,
    kind: SettingKind,
) -> SettingSpec {
    SettingSpec {
        id,
        group,
        title,
        detail,
        kind,
    }
}

pub const SETTINGS: &[SettingSpec] = &[
    setting(
        7,
        SettingGroup::Holds,
        "Tapping term",
        "Time that separates a tap from a hold",
        SettingKind::Milliseconds {
            step: 10,
            max: 1000,
        },
    ),
    setting(
        25,
        SettingGroup::Holds,
        "Quick tap term",
        "Window to repeat a key by tapping and holding it",
        SettingKind::Milliseconds {
            step: 10,
            max: 1000,
        },
    ),
    setting(
        27,
        SettingGroup::Holds,
        "Flow tap",
        "While typing fast, keys inside this time are always taps. 0 turns it off",
        SettingKind::Milliseconds { step: 10, max: 500 },
    ),
    setting(
        22,
        SettingGroup::Holds,
        "Permissive hold",
        "Hold wins when another key is tapped inside the term",
        SettingKind::Toggle,
    ),
    setting(
        23,
        SettingGroup::Holds,
        "Hold on other key press",
        "Hold wins as soon as another key goes down",
        SettingKind::Toggle,
    ),
    setting(
        26,
        SettingGroup::Holds,
        "Opposite hands",
        "Hold only wins with a key from the other half",
        SettingKind::Toggle,
    ),
    setting(
        24,
        SettingGroup::Holds,
        "Tap after a long press",
        "Sends the tap when a held key is released alone",
        SettingKind::Toggle,
    ),
    setting(
        2,
        SettingGroup::Typing,
        "Combo term",
        "Window to press every key of a combo",
        SettingKind::Milliseconds { step: 5, max: 500 },
    ),
    setting(
        3,
        SettingGroup::Typing,
        "Auto Shift",
        "Holding a letter a little longer types it in capitals",
        SettingKind::Toggle,
    ),
    setting(
        4,
        SettingGroup::Typing,
        "Auto Shift time",
        "How long to hold for the capital letter",
        SettingKind::Milliseconds { step: 5, max: 500 },
    ),
    setting(
        6,
        SettingGroup::Typing,
        "One-shot time",
        "How long OS and OSL keys wait for the next key",
        SettingKind::Milliseconds {
            step: 250,
            max: 10000,
        },
    ),
    setting(
        12,
        SettingGroup::Mouse,
        "Pointer speed",
        "Top speed of the mouse keys",
        SettingKind::Number { step: 1, max: 60 },
    ),
    setting(
        13,
        SettingGroup::Mouse,
        "Pointer acceleration",
        "Steps until the top speed. Lower is faster",
        SettingKind::Number { step: 5, max: 120 },
    ),
    setting(
        16,
        SettingGroup::Mouse,
        "Scroll speed",
        "Top speed of the wheel keys",
        SettingKind::Number { step: 1, max: 40 },
    ),
];

pub const LAYER_NAME_LENGTH: usize = 12;
const LAYER_APPS: usize = 32;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tint {
    #[default]
    None,
    Red,
    Orange,
    Yellow,
    Green,
    Blue,
    Purple,
}

impl Tint {
    pub const ALL: [Tint; 7] = [
        Tint::None,
        Tint::Red,
        Tint::Orange,
        Tint::Yellow,
        Tint::Green,
        Tint::Blue,
        Tint::Purple,
    ];
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppName {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LayerLabel {
    pub name: String,
    pub tint: Tint,
    pub apps: Vec<AppName>,
}

static UNLABELED: LayerLabel = LayerLabel {
    name: String::new(),
    tint: Tint::None,
    apps: Vec::new(),
};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    pub rows: u8,
    pub cols: u8,
    pub layers: Vec<Vec<Keycode>>,
    pub encoders: Vec<Vec<[Keycode; 2]>>,
    pub macros: Vec<Macro>,
    pub tap_dances: Vec<TapDance>,
    pub combos: Vec<Combo>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub key_overrides: Vec<KeyOverride>,
    pub lighting: Lighting,
    pub settings: BTreeMap<u16, u16>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub labels: Vec<LayerLabel>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    Key {
        layer: u8,
        row: u8,
        col: u8,
        code: Keycode,
    },
    Encoder {
        layer: u8,
        index: u8,
        clockwise: bool,
        code: Keycode,
    },
    TapDance {
        index: u8,
        value: TapDance,
    },
    Combo {
        index: u8,
        value: Combo,
    },
    KeyOverride {
        index: u8,
        value: KeyOverride,
    },
    Setting {
        id: u16,
        value: u16,
    },
    Macros(Vec<Macro>),
    Lighting(Lighting),
}

impl Snapshot {
    pub fn key(&self, layer: u8, row: u8, col: u8) -> Keycode {
        self.layers[layer as usize][self.position(row, col)]
    }

    pub fn set_key(&mut self, layer: u8, row: u8, col: u8, code: Keycode) {
        let position = self.position(row, col);
        self.layers[layer as usize][position] = code;
    }

    fn position(&self, row: u8, col: u8) -> usize {
        row as usize * self.cols as usize + col as usize
    }

    pub fn has_same_shape(&self, other: &Snapshot) -> bool {
        let shape = |snapshot: &Snapshot| {
            (
                (snapshot.rows, snapshot.cols),
                snapshot.layers.iter().map(Vec::len).collect::<Vec<_>>(),
                snapshot.encoders.iter().map(Vec::len).collect::<Vec<_>>(),
                snapshot.macros.len(),
                snapshot.tap_dances.len(),
                snapshot.combos.len(),
            )
        };
        shape(self) == shape(other)
    }

    pub fn layers_using(&self, code: Keycode) -> Vec<usize> {
        let knobs = |layer: usize| self.encoders.get(layer).into_iter().flatten().flatten();
        (0..self.layers.len())
            .flat_map(|layer| {
                let uses = self.layers[layer].iter().chain(knobs(layer));
                uses.filter(|used| **used == code).map(move |_| layer)
            })
            .collect()
    }

    fn is_empty_layer(&self, layer: usize) -> bool {
        let empty = |code: &Keycode| matches!(*code, Keycode::NONE | Keycode::TRANSPARENT);
        self.layers[layer].iter().all(empty)
            && self
                .encoders
                .get(layer)
                .is_none_or(|knobs| knobs.iter().flatten().all(empty))
    }

    pub fn used_layers(&self) -> usize {
        (0..self.layers.len())
            .rposition(|layer| !self.is_empty_layer(layer))
            .map_or(1, |last| last + 1)
    }

    pub fn remove_layer(&mut self, removed: u8) {
        let index = usize::from(removed);
        let last = self.layers.len() - 1;
        let last_is_empty = self.is_empty_layer(last);
        self.layers[index..].rotate_left(1);
        if !last_is_empty {
            self.layers[last].fill(Keycode::TRANSPARENT);
        } else if last > index {
            self.layers[last] = self.layers[last - 1].clone();
        }
        if let Some(knobs) = self
            .encoders
            .get_mut(index..)
            .filter(|knobs| !knobs.is_empty())
        {
            knobs.rotate_left(1);
            let end = knobs.len() - 1;
            if !last_is_empty {
                knobs[end].fill([Keycode::TRANSPARENT; 2]);
            } else if end > 0 {
                knobs[end] = knobs[end - 1].clone();
            }
        }
        if index < self.labels.len() {
            self.labels.remove(index);
        }
        self.map_layers(|layer| match layer.cmp(&removed) {
            Ordering::Less => Some(layer),
            Ordering::Equal => None,
            Ordering::Greater => Some(layer - 1),
        });
    }

    pub fn move_layer(&mut self, from: u8, to: u8) {
        let (start, end) = (usize::from(from), usize::from(to));
        fn shift<T>(list: &mut Vec<T>, from: usize, to: usize) {
            if from.max(to) < list.len() {
                let moved = list.remove(from);
                list.insert(to, moved);
            }
        }
        let count = self.layers.len();
        self.labels.resize(count, LayerLabel::default());
        shift(&mut self.layers, start, end);
        shift(&mut self.encoders, start, end);
        shift(&mut self.labels, start, end);
        self.tidy_labels();
        self.map_layers(|layer| {
            Some(if layer == from {
                to
            } else if (from + 1..=to).contains(&layer) {
                layer - 1
            } else if (to..from).contains(&layer) {
                layer + 1
            } else {
                layer
            })
        });
    }

    pub fn copy_layer(&mut self, from: u8, to: u8) {
        let (from, to) = (usize::from(from), usize::from(to));
        self.layers[to] = self.layers[from].clone();
        if from.max(to) < self.encoders.len() {
            self.encoders[to] = self.encoders[from].clone();
        }
        let LayerLabel { name, tint, .. } = self.label(from as u8).clone();
        self.edit_label(to as u8, |label| {
            *label = LayerLabel {
                name,
                tint,
                apps: Vec::new(),
            }
        });
    }

    pub fn label(&self, layer: u8) -> &LayerLabel {
        self.labels.get(usize::from(layer)).unwrap_or(&UNLABELED)
    }

    pub fn edit_label(&mut self, layer: u8, change: impl FnOnce(&mut LayerLabel)) {
        let index = usize::from(layer);
        if self.labels.len() <= index {
            self.labels.resize(index + 1, LayerLabel::default());
        }
        change(&mut self.labels[index]);
        self.tidy_labels();
    }

    pub fn follow_app(&mut self, layer: u8, app: AppName) {
        for label in &mut self.labels {
            label.apps.retain(|known| known.id != app.id);
        }
        self.edit_label(layer, |label| label.apps.push(app));
    }

    pub fn layer_for_app(&self, id: &str) -> u8 {
        self.labels
            .iter()
            .position(|label| label.apps.iter().any(|app| app.id == id))
            .map_or(0, |layer| layer as u8)
    }

    pub fn labeled_layers(&self) -> usize {
        self.labels
            .iter()
            .rposition(|label| *label != UNLABELED)
            .map_or(0, |last| last + 1)
    }

    pub fn tidy_labels(&mut self) {
        self.labels.truncate(self.layers.len());
        for label in &mut self.labels {
            label.name = label
                .name
                .chars()
                .filter(|letter| !letter.is_control())
                .take(LAYER_NAME_LENGTH)
                .collect();
            label.apps.truncate(LAYER_APPS);
        }
        self.labels.truncate(self.labeled_layers());
    }

    fn map_layers(&mut self, map: impl Fn(u8) -> Option<u8>) {
        for code in self.codes_mut() {
            *code = code.map_layer(&map);
        }
    }

    fn codes_mut(&mut self) -> impl Iterator<Item = &mut Keycode> {
        let steps = self.macros.iter_mut().flatten();
        let typed = steps.filter_map(|step| match step {
            MacroAction::Tap(code) | MacroAction::Down(code) | MacroAction::Up(code) => Some(code),
            _ => None,
        });
        let dances = self.tap_dances.iter_mut().flat_map(|entry| {
            [
                &mut entry.on_tap,
                &mut entry.on_hold,
                &mut entry.on_double_tap,
                &mut entry.on_tap_hold,
            ]
        });
        let combos = self
            .combos
            .iter_mut()
            .flat_map(|combo| combo.inputs.iter_mut().chain([&mut combo.output]));
        self.layers
            .iter_mut()
            .flatten()
            .chain(self.encoders.iter_mut().flatten().flatten())
            .chain(typed)
            .chain(dances)
            .chain(combos)
    }

    pub fn fitted_to(mut self, device: &Snapshot) -> Option<Snapshot> {
        let layers = device.layers.len();
        if self.layers.len() > layers && self.used_layers() > layers {
            return None;
        }
        self.layers.truncate(layers);
        self.encoders.truncate(layers);
        let missing = self.layers.len().min(layers);
        self.layers.extend_from_slice(&device.layers[missing..]);
        let missing = self.encoders.len().min(device.encoders.len());
        self.encoders.extend_from_slice(&device.encoders[missing..]);
        self.has_same_shape(device).then_some(self)
    }

    pub fn changes_to(&self, target: &Snapshot) -> Vec<Change> {
        let mut changes = Vec::new();
        for (layer, (current, wanted)) in self.layers.iter().zip(&target.layers).enumerate() {
            for (position, (from, to)) in current.iter().zip(wanted).enumerate() {
                if from != to {
                    changes.push(Change::Key {
                        layer: layer as u8,
                        row: (position / self.cols as usize) as u8,
                        col: (position % self.cols as usize) as u8,
                        code: *to,
                    });
                }
            }
        }
        for (layer, (current, wanted)) in self.encoders.iter().zip(&target.encoders).enumerate() {
            for (index, (from, to)) in current.iter().zip(wanted).enumerate() {
                for direction in 0..2 {
                    if from[direction] != to[direction] {
                        changes.push(Change::Encoder {
                            layer: layer as u8,
                            index: index as u8,
                            clockwise: direction == 1,
                            code: to[direction],
                        });
                    }
                }
            }
        }
        for (index, (from, to)) in self.tap_dances.iter().zip(&target.tap_dances).enumerate() {
            if from != to {
                changes.push(Change::TapDance {
                    index: index as u8,
                    value: *to,
                });
            }
        }
        for (index, (from, to)) in self.combos.iter().zip(&target.combos).enumerate() {
            if from != to {
                changes.push(Change::Combo {
                    index: index as u8,
                    value: *to,
                });
            }
        }
        for (index, (from, to)) in self
            .key_overrides
            .iter()
            .zip(&target.key_overrides)
            .enumerate()
        {
            if from != to {
                changes.push(Change::KeyOverride {
                    index: index as u8,
                    value: *to,
                });
            }
        }
        for (id, value) in &target.settings {
            if self
                .settings
                .get(id)
                .is_some_and(|current| current != value)
            {
                changes.push(Change::Setting {
                    id: *id,
                    value: *value,
                });
            }
        }
        if self.macros != target.macros {
            changes.push(Change::Macros(target.macros.clone()));
        }
        if self.lighting != target.lighting {
            changes.push(Change::Lighting(target.lighting));
        }
        changes
    }
}

impl Change {
    pub fn requires_unlock(&self) -> bool {
        let boots = |code: &Keycode| *code == Keycode::BOOTLOADER;
        match self {
            Change::Macros(_) => true,
            Change::Key { code, .. } | Change::Encoder { code, .. } => boots(code),
            Change::Combo { value, .. } => boots(&value.output),
            Change::KeyOverride { value, .. } => boots(&value.replacement),
            Change::TapDance { value, .. } => [
                value.on_tap,
                value.on_hold,
                value.on_double_tap,
                value.on_tap_hold,
            ]
            .iter()
            .any(boots),
            Change::Setting { .. } | Change::Lighting(_) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::macros::MacroAction;

    fn sample() -> Snapshot {
        Snapshot {
            rows: 2,
            cols: 2,
            layers: vec![vec![Keycode(4); 4]; 2],
            encoders: vec![vec![[Keycode(0xAA), Keycode(0xA9)]]; 2],
            macros: vec![vec![]],
            tap_dances: vec![TapDance::default()],
            combos: vec![Combo::default()],
            key_overrides: Vec::new(),
            lighting: Lighting::default(),
            settings: BTreeMap::from([(7, 200)]),
            labels: Vec::new(),
        }
    }

    fn numbered() -> Snapshot {
        let mut snapshot = Snapshot {
            rows: 1,
            cols: 1,
            layers: [10, 11, 12, 13].map(|code| vec![Keycode(code)]).to_vec(),
            encoders: vec![vec![]; 4],
            combos: vec![Combo {
                output: Keycode::momentary(3),
                inputs: [1, 2, 3, 0].map(Keycode::momentary),
            }],
            ..Snapshot::default()
        };
        snapshot.edit_label(3, |label| label.name = "Games".into());
        snapshot
    }

    #[test]
    fn moving_a_layer_takes_its_name_and_references_along() {
        let mut snapshot = numbered();
        let before = snapshot.clone();
        snapshot.move_layer(3, 1);
        let codes: Vec<_> = snapshot.layers.iter().map(|layer| layer[0].0).collect();
        assert_eq!(codes, [10, 13, 11, 12]);
        assert_eq!(snapshot.label(1).name, "Games");
        assert_eq!(snapshot.label(3).name, "");
        assert_eq!(snapshot.combos[0].output, Keycode::momentary(1));
        assert_eq!(
            snapshot.combos[0].inputs,
            [2, 3, 1, 0].map(Keycode::momentary)
        );
        snapshot.move_layer(1, 3);
        assert_eq!(snapshot, before);
    }

    #[test]
    fn copying_a_layer_leaves_its_apps_behind() {
        let mut snapshot = numbered();
        let app = |id: &str| AppName {
            id: id.into(),
            name: id.into(),
        };
        snapshot.follow_app(3, app("game"));
        snapshot.copy_layer(3, 2);
        assert_eq!(snapshot.layers[2], snapshot.layers[3]);
        assert_eq!(snapshot.label(2).name, "Games");
        assert!(snapshot.label(2).apps.is_empty());
        assert_eq!(snapshot.layer_for_app("game"), 3);
        snapshot.follow_app(1, app("game"));
        assert_eq!(snapshot.layer_for_app("game"), 1);
        assert!(snapshot.label(3).apps.is_empty());
        assert_eq!(snapshot.layer_for_app("other"), 0);
        snapshot.remove_layer(1);
        assert_eq!(snapshot.layer_for_app("game"), 0);
        assert_eq!(snapshot.label(2).name, "Games");
    }

    #[test]
    fn labels_are_cleaned_and_absent_from_old_files() {
        let mut snapshot = numbered();
        snapshot.edit_label(2, |label| label.name = "Navigation\nand more".into());
        assert_eq!(snapshot.label(2).name, "Navigationan");
        assert_eq!(snapshot.labeled_layers(), 4);
        snapshot.edit_label(3, |label| label.name.clear());
        assert_eq!(snapshot.labels.len(), 3);
        snapshot.labels.clear();
        let saved = serde_json::to_string(&snapshot).unwrap();
        assert!(!saved.contains("labels"));
        assert_eq!(serde_json::from_str::<Snapshot>(&saved).unwrap(), snapshot);
    }

    #[test]
    fn removing_a_layer_closes_the_gap_and_fixes_what_pointed_to_it() {
        let filled = |code: u16| vec![Keycode(code); 2];
        let mut snapshot = Snapshot {
            rows: 1,
            cols: 2,
            layers: vec![
                vec![Keycode::momentary(1), Keycode::momentary(2)],
                filled(5),
                filled(6),
                filled(1),
            ],
            encoders: [7, 8, 9, 1].map(|code| vec![[Keycode(code); 2]]).to_vec(),
            macros: vec![vec![
                MacroAction::Tap(Keycode::to_layer(2)),
                MacroAction::Delay(9),
            ]],
            tap_dances: vec![TapDance {
                on_hold: Keycode::momentary(1),
                ..TapDance::default()
            }],
            combos: vec![Combo {
                output: Keycode::toggle_layer(2),
                ..Combo::default()
            }],
            ..Snapshot::default()
        };
        snapshot.remove_layer(1);
        assert_eq!(snapshot.layers[0], [Keycode::NONE, Keycode::momentary(1)]);
        assert_eq!(snapshot.layers[1..], [filled(6), filled(1), filled(1)]);
        let knobs: Vec<_> = snapshot
            .encoders
            .iter()
            .map(|knobs| knobs[0][0].0)
            .collect();
        assert_eq!(knobs, [7, 9, 1, 1]);
        assert_eq!(
            snapshot.macros[0][0],
            MacroAction::Tap(Keycode::to_layer(1))
        );
        assert_eq!(snapshot.tap_dances[0].on_hold, Keycode::NONE);
        assert_eq!(snapshot.combos[0].output, Keycode::toggle_layer(1));

        snapshot.layers[3] = filled(4);
        snapshot.remove_layer(3);
        assert_eq!(snapshot.layers[3], filled(1));
        assert_eq!(snapshot.used_layers(), 2);
    }

    #[test]
    fn reports_only_what_differs() {
        let current = sample();
        assert!(current.changes_to(&current).is_empty());

        let mut target = current.clone();
        target.set_key(1, 1, 0, Keycode(5));
        target.encoders[0][0][1] = Keycode(6);
        target.settings.insert(7, 180);
        assert_eq!(
            current.changes_to(&target),
            vec![
                Change::Key {
                    layer: 1,
                    row: 1,
                    col: 0,
                    code: Keycode(5)
                },
                Change::Encoder {
                    layer: 0,
                    index: 0,
                    clockwise: true,
                    code: Keycode(6)
                },
                Change::Setting { id: 7, value: 180 },
            ]
        );
    }

    #[test]
    fn macros_and_bootloader_keys_need_an_unlocked_keyboard() {
        let current = sample();
        let mut target = current.clone();
        target.macros[0].push(MacroAction::Text("a".into()));
        target.combos[0].output = Keycode::BOOTLOADER;
        target.lighting.hue = 9;
        let needs: Vec<_> = current
            .changes_to(&target)
            .iter()
            .map(Change::requires_unlock)
            .collect();
        assert_eq!(needs, [true, true, false]);
    }

    #[test]
    fn a_backup_fits_a_keyboard_with_more_or_fewer_layers() {
        let small = sample();
        let mut large = small.clone();
        large.layers.resize(16, vec![Keycode::TRANSPARENT; 4]);
        large
            .encoders
            .resize(16, vec![[Keycode::TRANSPARENT; 2]; small.encoders[0].len()]);
        assert_eq!(large.used_layers(), 2);
        let grown = small.clone().fitted_to(&large).unwrap();
        assert!(large.changes_to(&grown).is_empty());
        assert_eq!(large.clone().fitted_to(&small).unwrap(), small);
        large.layers[9][0] = Keycode(4);
        assert_eq!(large.used_layers(), 10);
        assert!(large.fitted_to(&small).is_none());
    }

    #[test]
    fn shape_mismatch_is_detected() {
        let current = sample();
        let mut other = current.clone();
        assert!(current.has_same_shape(&other));
        other.layers.pop();
        assert!(!current.has_same_shape(&other));
    }
}
