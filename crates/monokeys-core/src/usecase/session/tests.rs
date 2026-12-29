use super::*;
use crate::domain::{
    keycode::Keycode,
    layout::Definition,
    macros::MacroAction,
    snapshot::{Combo, TapDance},
};
use serde_json::json;
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

struct Memory {
    keys: Vec<Vec<Keycode>>,
    encoders: Vec<[Keycode; 2]>,
    macros: Vec<u8>,
    tap_dance: TapDance,
    combo: Combo,
    lighting: Lighting,
    saved_lighting: Lighting,
    settings: BTreeMap<u16, u16>,
    unlocked: bool,
    ignore_writes: bool,
    macro_writes: usize,
}

#[derive(Clone)]
struct FakeKeyboard(Arc<Mutex<Memory>>);

impl FakeKeyboard {
    fn new() -> Self {
        Self(Arc::new(Mutex::new(Memory {
            keys: vec![vec![Keycode(4), Keycode(5)]; 2],
            encoders: vec![[Keycode(0xAA), Keycode(0xA9)]; 2],
            macros: vec![0; 64],
            tap_dance: TapDance::default(),
            combo: Combo::default(),
            lighting: Lighting::default(),
            saved_lighting: Lighting::default(),
            settings: BTreeMap::from([(7, 200)]),
            unlocked: false,
            ignore_writes: false,
            macro_writes: 0,
        })))
    }

    fn memory(&self) -> std::sync::MutexGuard<'_, Memory> {
        self.0.lock().unwrap()
    }
}

impl Keyboard for FakeKeyboard {
    fn info(&mut self) -> Result<DeviceInfo, DeviceError> {
        let definition = Definition::parse(&json!({
            "matrix": {"rows": 1, "cols": 2},
            "layouts": {"keymap": [["0,0", "0,1", "0,0\n\n\n\n\n\n\n\n\ne"]]}
        }))
        .unwrap();
        Ok(DeviceInfo {
            usb: None,
            definition,
            uid: 1,
            vial_protocol: 6,
            via_protocol: 9,
            layers: 2,
            macro_count: 2,
            macro_capacity: 64,
            tap_dance_count: 1,
            combo_count: 1,
            key_override_count: 0,
        })
    }
    fn read_keymap(&mut self, _: u8, _: u8, _: u8) -> Result<Vec<Vec<Keycode>>, DeviceError> {
        Ok(self.memory().keys.clone())
    }
    fn read_key(&mut self, layer: u8, _: u8, col: u8) -> Result<Keycode, DeviceError> {
        Ok(self.memory().keys[layer as usize][col as usize])
    }
    fn write_key(&mut self, layer: u8, _: u8, col: u8, code: Keycode) -> Result<(), DeviceError> {
        let mut memory = self.memory();
        if !memory.ignore_writes {
            memory.keys[layer as usize][col as usize] = code;
        }
        Ok(())
    }
    fn read_encoder(&mut self, layer: u8, _: u8) -> Result<[Keycode; 2], DeviceError> {
        Ok(self.memory().encoders[layer as usize])
    }
    fn write_encoder(
        &mut self,
        layer: u8,
        _: u8,
        clockwise: bool,
        code: Keycode,
    ) -> Result<(), DeviceError> {
        self.memory().encoders[layer as usize][clockwise as usize] = code;
        Ok(())
    }
    fn read_macros(&mut self, _: u16) -> Result<Vec<u8>, DeviceError> {
        Ok(self.memory().macros.clone())
    }
    fn write_macros(&mut self, offset: u16, bytes: &[u8]) -> Result<(), DeviceError> {
        let mut memory = self.memory();
        memory.macro_writes += 1;
        if memory.unlocked {
            let offset = offset as usize;
            memory.macros[offset..offset + bytes.len()].copy_from_slice(bytes);
        }
        Ok(())
    }
    fn read_tap_dance(&mut self, _: u8) -> Result<TapDance, DeviceError> {
        Ok(self.memory().tap_dance)
    }
    fn write_tap_dance(&mut self, _: u8, value: &TapDance) -> Result<(), DeviceError> {
        self.memory().tap_dance = *value;
        Ok(())
    }
    fn read_combo(&mut self, _: u8) -> Result<Combo, DeviceError> {
        Ok(self.memory().combo)
    }
    fn write_combo(&mut self, _: u8, value: &Combo) -> Result<(), DeviceError> {
        self.memory().combo = *value;
        Ok(())
    }
    fn read_lighting(&mut self) -> Result<Lighting, DeviceError> {
        Ok(self.memory().lighting)
    }
    fn preview_lighting(&mut self, value: &Lighting) -> Result<(), DeviceError> {
        self.memory().lighting = *value;
        Ok(())
    }
    fn save_lighting(&mut self) -> Result<(), DeviceError> {
        let mut memory = self.memory();
        memory.saved_lighting = memory.lighting;
        Ok(())
    }
    fn read_setting(&mut self, id: u16, _: usize) -> Result<Option<u16>, DeviceError> {
        Ok(self.memory().settings.get(&id).copied())
    }
    fn write_setting(&mut self, id: u16, _: usize, value: u16) -> Result<(), DeviceError> {
        self.memory().settings.insert(id, value);
        Ok(())
    }
    fn unlock_status(&mut self) -> Result<UnlockStatus, DeviceError> {
        Ok(UnlockStatus {
            unlocked: self.memory().unlocked,
            in_progress: false,
            keys: vec![(0, 0)],
        })
    }
    fn start_unlock(&mut self) -> Result<(), DeviceError> {
        Ok(())
    }
    fn poll_unlock(&mut self) -> Result<UnlockProgress, DeviceError> {
        Ok(UnlockProgress {
            unlocked: self.memory().unlocked,
            remaining: 0,
        })
    }
    fn pressed_keys(&mut self, _: u8, _: u8) -> Result<Vec<(u8, u8)>, DeviceError> {
        Ok(vec![(0, 1)])
    }

    fn lock(&mut self) -> Result<(), DeviceError> {
        self.memory().unlocked = false;
        Ok(())
    }

    fn screen(
        &mut self,
        _: crate::domain::screen::Side,
        _: crate::domain::screen::ScreenRequest,
    ) -> Result<Option<crate::domain::screen::ScreenStatus>, DeviceError> {
        Ok(None)
    }
}

#[derive(Clone, Default)]
struct FakeBackups(Arc<Mutex<Vec<Snapshot>>>);

impl BackupStore for FakeBackups {
    fn save_automatic(&self, _: u64, snapshot: &Snapshot) -> Result<PathBuf, BackupError> {
        self.0.lock().unwrap().push(snapshot.clone());
        Ok(PathBuf::from("backup.json"))
    }
}

fn open() -> (Session, FakeKeyboard, FakeBackups) {
    let keyboard = FakeKeyboard::new();
    let backups = FakeBackups::default();
    let session = Session::open(Box::new(keyboard.clone()), Box::new(backups.clone())).unwrap();
    (session, keyboard, backups)
}

#[test]
fn applies_every_kind_of_change_after_a_backup() {
    let (mut session, keyboard, backups) = open();
    let original = session.current().clone();
    let mut target = original.clone();
    target.set_key(1, 0, 1, Keycode(0x5221));
    target.encoders[0][0][0] = Keycode(6);
    target.tap_dances[0].on_tap = Keycode(7);
    target.combos[0].output = Keycode(8);
    target.settings.insert(7, 170);
    target.lighting.hue = 99;

    let applied = session.apply(&target).unwrap();

    assert_eq!(applied.snapshot, target);
    assert_eq!(*backups.0.lock().unwrap(), [original]);
    let memory = keyboard.memory();
    assert_eq!(memory.keys[1][1], Keycode(0x5221));
    assert_eq!(memory.encoders[0][0], Keycode(6));
    assert_eq!(memory.saved_lighting.hue, 99);
}

#[test]
fn locked_keyboard_blocks_macros_before_anything_is_written() {
    let (mut session, keyboard, backups) = open();
    let mut target = session.current().clone();
    target.set_key(0, 0, 0, Keycode(9));
    target.macros[0] = vec![MacroAction::Text("hi".into())];

    assert!(matches!(session.apply(&target), Err(SessionError::Locked)));

    assert_eq!(keyboard.memory().keys[0][0], Keycode(4));
    assert!(backups.0.lock().unwrap().is_empty());
}

#[test]
fn macros_write_only_changed_blocks_and_relock() {
    let (mut session, keyboard, _) = open();
    keyboard.memory().unlocked = true;
    let mut target = session.current().clone();
    target.macros[1] = vec![MacroAction::Text("hi".into())];

    session.apply(&target).unwrap();

    let memory = keyboard.memory();
    assert_eq!(memory.macros[..5], [0, b'h', b'i', 0, 0]);
    assert_eq!(memory.macro_writes, 1);
    assert!(!memory.unlocked);
}

#[test]
fn reports_changes_the_keyboard_dropped() {
    let (mut session, keyboard, _) = open();
    keyboard.memory().ignore_writes = true;
    let mut target = session.current().clone();
    target.set_key(0, 0, 0, Keycode(9));
    assert!(matches!(
        session.apply(&target),
        Err(SessionError::NotApplied(1))
    ));
}

#[test]
fn refuses_a_backup_from_another_keyboard() {
    let (mut session, _, backups) = open();
    let mut target = session.current().clone();
    target.layers.pop();
    assert!(matches!(
        session.apply(&target),
        Err(SessionError::IncompatibleLayout)
    ));
    assert!(backups.0.lock().unwrap().is_empty());
}

#[test]
fn lighting_changed_on_the_keyboard_meanwhile_is_not_a_failure() {
    let (mut session, keyboard, backups) = open();
    let mut target = session.current().clone();
    target.set_key(0, 0, 0, Keycode(9));
    keyboard.memory().lighting.effect = 3;

    let applied = session.apply(&target).unwrap();

    assert_eq!(applied.snapshot.lighting.effect, 3);
    assert_eq!(backups.0.lock().unwrap()[0].lighting.effect, 3);
}
