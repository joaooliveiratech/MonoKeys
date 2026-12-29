use crate::domain::{
    keycode::Keycode,
    layout::Control,
    macros::MacroAction,
    snapshot::{Change, Snapshot},
};

use std::cell::OnceCell;

const HISTORY_LIMIT: usize = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Control { layer: u8, control: Control },
    TapDance { index: usize, field: usize },
    Combo { index: usize, field: usize },
    Macro { index: usize, step: usize },
}

pub struct Editor {
    device: Snapshot,
    draft: Snapshot,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    changes: OnceCell<Vec<Change>>,
    used_layers: OnceCell<usize>,
}

impl Editor {
    pub fn new(device: Snapshot) -> Self {
        Self {
            draft: device.clone(),
            device,
            undo: Vec::new(),
            redo: Vec::new(),
            changes: OnceCell::new(),
            used_layers: OnceCell::new(),
        }
    }

    pub fn device(&self) -> &Snapshot {
        &self.device
    }

    pub fn draft(&self) -> &Snapshot {
        &self.draft
    }

    pub fn changes(&self) -> &[Change] {
        self.changes
            .get_or_init(|| self.device.changes_to(&self.draft))
    }

    pub fn used_layers(&self) -> usize {
        *self
            .used_layers
            .get_or_init(|| self.draft.used_layers().max(self.draft.labeled_layers()))
    }

    fn forget_derived(&mut self) {
        self.changes.take();
        self.used_layers.take();
    }

    pub fn edit(&mut self, change: impl FnOnce(&mut Snapshot)) {
        let before = self.draft.clone();
        change(&mut self.draft);
        if self.draft != before {
            self.forget_derived();
            self.undo.push(before);
            self.redo.clear();
            if self.undo.len() > HISTORY_LIMIT {
                self.undo.remove(0);
            }
        }
    }

    pub fn edit_without_history(&mut self, change: impl FnOnce(&mut Snapshot)) {
        change(&mut self.draft);
        self.forget_derived();
    }

    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.undo.pop() else {
            return false;
        };
        self.redo.push(std::mem::replace(&mut self.draft, previous));
        self.forget_derived();
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo.pop() else {
            return false;
        };
        self.undo.push(std::mem::replace(&mut self.draft, next));
        self.forget_derived();
        true
    }

    pub fn discard(&mut self) {
        let device = self.device.clone();
        self.edit(|draft| *draft = device);
    }

    pub fn adapted(&self, snapshot: Snapshot) -> Option<Snapshot> {
        let mut snapshot = snapshot.fitted_to(&self.device)?;
        snapshot.settings = self
            .device
            .settings
            .iter()
            .map(|(id, value)| (*id, *snapshot.settings.get(id).unwrap_or(value)))
            .collect();
        if snapshot.labels.is_empty() {
            snapshot.labels.clone_from(&self.draft.labels);
        }
        snapshot.tidy_labels();
        Some(snapshot)
    }

    pub fn load(&mut self, snapshot: Snapshot) -> bool {
        let adapted = self.adapted(snapshot);
        let compatible = adapted.is_some();
        if let Some(snapshot) = adapted {
            self.edit(|draft| *draft = snapshot);
        }
        compatible
    }

    pub fn settle_labels(&mut self) -> bool {
        let settled = self.changes().is_empty();
        if settled {
            self.device.labels.clone_from(&self.draft.labels);
        }
        settled
    }

    pub fn applied(&mut self, device: Snapshot) {
        *self = Self::new(device);
    }

    pub fn reconnected(&mut self, device: Snapshot) {
        if self.changes().is_empty() || !device.has_same_shape(&self.draft) {
            self.applied(device);
        } else {
            self.device = device;
            self.forget_derived();
        }
    }

    pub fn code_at(&self, slot: Slot) -> Option<Keycode> {
        let draft = &self.draft;
        match slot {
            Slot::Control { layer, control } => Some(code_of(draft, layer, control)),
            Slot::TapDance { index, field } => {
                let entry = draft.tap_dances.get(index)?;
                [
                    entry.on_tap,
                    entry.on_hold,
                    entry.on_double_tap,
                    entry.on_tap_hold,
                ]
                .get(field)
                .copied()
            }
            Slot::Combo { index, field } => {
                let combo = draft.combos.get(index)?;
                combo.inputs.get(field).copied().or(Some(combo.output))
            }
            Slot::Macro { index, step } => match draft.macros.get(index)?.get(step)? {
                MacroAction::Tap(code) | MacroAction::Down(code) | MacroAction::Up(code) => {
                    Some(*code)
                }
                _ => None,
            },
        }
    }

    pub fn assign(&mut self, slot: Slot, code: Keycode) {
        self.edit(|draft| match slot {
            Slot::Control { layer, control } => match control {
                Control::Key { row, col } => draft.set_key(layer, row, col, code),
                Control::Encoder { index, clockwise } => {
                    draft.encoders[layer as usize][index as usize][clockwise as usize] = code
                }
            },
            Slot::TapDance { index, field } => {
                let entry = &mut draft.tap_dances[index];
                if entry.tapping_term == 0 {
                    entry.tapping_term = 200;
                }
                *match field {
                    0 => &mut entry.on_tap,
                    1 => &mut entry.on_hold,
                    2 => &mut entry.on_double_tap,
                    _ => &mut entry.on_tap_hold,
                } = code;
            }
            Slot::Combo { index, field } => {
                let combo = &mut draft.combos[index];
                *combo.inputs.get_mut(field).unwrap_or(&mut combo.output) = code;
            }
            Slot::Macro { index, step } => {
                if let Some(
                    MacroAction::Tap(current)
                    | MacroAction::Down(current)
                    | MacroAction::Up(current),
                ) = draft.macros[index].get_mut(step)
                {
                    *current = code;
                }
            }
        });
    }

    pub fn is_changed(&self, layer: u8, control: Control) -> bool {
        code_of(&self.device, layer, control) != code_of(&self.draft, layer, control)
    }
}

fn code_of(snapshot: &Snapshot, layer: u8, control: Control) -> Keycode {
    match control {
        Control::Key { row, col } => snapshot.key(layer, row, col),
        Control::Encoder { index, clockwise } => {
            snapshot.encoders[layer as usize][index as usize][clockwise as usize]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::snapshot::{Combo, TapDance};

    fn editor() -> Editor {
        Editor::new(Snapshot {
            rows: 1,
            cols: 2,
            layers: vec![vec![Keycode(4), Keycode(5)]],
            encoders: vec![vec![[Keycode(1), Keycode(2)]]],
            macros: vec![vec![MacroAction::Tap(Keycode(4)), MacroAction::Delay(10)]],
            tap_dances: vec![TapDance::default()],
            combos: vec![Combo::default()],
            ..Snapshot::default()
        })
    }

    fn key(col: u8) -> Slot {
        Slot::Control {
            layer: 0,
            control: Control::Key { row: 0, col },
        }
    }

    #[test]
    fn names_settle_only_when_nothing_else_is_pending() {
        let mut editor = editor();
        editor.edit(|draft| draft.edit_label(0, |label| label.name = "Base".into()));
        assert!(editor.changes().is_empty());
        assert!(editor.settle_labels());
        editor.assign(key(0), Keycode(9));
        editor.edit(|draft| draft.edit_label(0, |label| label.name = "Other".into()));
        assert!(!editor.settle_labels());
        editor.discard();
        assert_eq!(editor.draft().label(0).name, "Base");

        let mut nameless = editor.device().clone();
        nameless.labels.clear();
        assert!(editor.load(nameless));
        assert_eq!(editor.draft().label(0).name, "Base");
    }

    #[test]
    fn loads_a_backup_from_a_firmware_with_other_settings() {
        let mut device = editor().draft().clone();
        device.settings = [(7, 200), (22, 0)].into();
        let mut backup = device.clone();
        backup.settings = [(7, 180), (99, 5)].into();
        let mut editor = Editor::new(device);
        assert!(editor.load(backup));
        assert_eq!(editor.draft().settings, [(7, 180), (22, 0)].into());
        assert_eq!(editor.changes().len(), 1);
    }

    #[test]
    fn assigns_every_kind_of_slot() {
        let mut editor = editor();
        let encoder = Slot::Control {
            layer: 0,
            control: Control::Encoder {
                index: 0,
                clockwise: true,
            },
        };
        let slots = [
            key(1),
            encoder,
            Slot::TapDance { index: 0, field: 3 },
            Slot::Combo { index: 0, field: 2 },
            Slot::Combo { index: 0, field: 4 },
            Slot::Macro { index: 0, step: 0 },
        ];
        for (offset, slot) in slots.into_iter().enumerate() {
            let code = Keycode(100 + offset as u16);
            editor.assign(slot, code);
            assert_eq!(editor.code_at(slot), Some(code), "{slot:?}");
        }
        let draft = editor.draft();
        assert_eq!(draft.layers[0], [Keycode(4), Keycode(100)]);
        assert_eq!(draft.encoders[0][0], [Keycode(1), Keycode(101)]);
        assert_eq!(draft.tap_dances[0].on_tap_hold, Keycode(102));
        assert_eq!(draft.tap_dances[0].tapping_term, 200);
        assert_eq!(draft.combos[0].inputs[2], Keycode(103));
        assert_eq!(draft.combos[0].output, Keycode(104));
        assert_eq!(draft.macros[0][0], MacroAction::Tap(Keycode(105)));
    }

    #[test]
    fn undo_and_redo_walk_the_history() {
        let mut editor = editor();
        editor.assign(key(0), Keycode(9));
        editor.assign(key(0), Keycode(9));
        editor.assign(key(0), Keycode(10));
        assert!(editor.undo());
        assert_eq!(editor.code_at(key(0)), Some(Keycode(9)));
        assert!(editor.undo());
        assert!(editor.changes().is_empty());
        assert!(!editor.undo());
        assert!(editor.redo());
        assert_eq!(editor.code_at(key(0)), Some(Keycode(9)));
        editor.assign(key(0), Keycode(11));
        assert!(!editor.redo());
    }

    #[test]
    fn discard_can_be_undone() {
        let mut editor = editor();
        editor.assign(key(0), Keycode(9));
        editor.discard();
        assert!(editor.changes().is_empty());
        assert!(editor.undo());
        assert_eq!(editor.changes().len(), 1);
    }

    #[test]
    fn reconnecting_keeps_pending_edits() {
        let mut editor = editor();
        let device = editor.device().clone();
        editor.assign(key(0), Keycode(9));
        editor.reconnected(device.clone());
        assert_eq!(editor.changes().len(), 1);

        let mut other = device;
        other.layers.push(vec![Keycode(0); 2]);
        editor.reconnected(other);
        assert!(editor.changes().is_empty());
    }

    #[test]
    fn incompatible_backups_leave_the_draft_alone() {
        let mut editor = editor();
        assert!(!editor.load(Snapshot::default()));
        assert!(editor.changes().is_empty());
    }
}
