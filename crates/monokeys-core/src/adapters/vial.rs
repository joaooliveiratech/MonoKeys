use crate::domain::{
    keycode::Keycode,
    layout::Definition,
    port::{DeviceError, DeviceInfo, Keyboard, UnlockProgress, UnlockStatus, UsbIdentity},
    screen::{ScreenRequest, ScreenResult, ScreenStatus, Side},
    snapshot::{Combo, KeyOverride, Lighting, TapDance},
};
use std::io::{self, Write};

pub const PACKET_SIZE: usize = 32;
pub type Packet = [u8; PACKET_SIZE];

const CHUNK_SIZE: usize = 28;
const MAX_DEFINITION_SIZE: usize = 64 * 1024;
const MAX_DEFINITION_TEXT: usize = 1024 * 1024;
const SUPPORTED_VIAL_PROTOCOL: u32 = 6;

const GET_PROTOCOL: u8 = 0x01;
const GET_VALUE: u8 = 0x02;
const PRESSED_KEYS: u8 = 0x03;
const GET_KEYCODE: u8 = 0x04;
const SET_KEYCODE: u8 = 0x05;
const SET_LIGHTING: u8 = 0x07;
const GET_LIGHTING: u8 = 0x08;
const SAVE_LIGHTING: u8 = 0x09;
const MACRO_COUNT: u8 = 0x0C;
const MACRO_CAPACITY: u8 = 0x0D;
const GET_MACROS: u8 = 0x0E;
const SET_MACROS: u8 = 0x0F;
const LAYER_COUNT: u8 = 0x11;
const GET_KEYMAP: u8 = 0x12;

const VIAL: u8 = 0xFE;
const VIAL_ID: u8 = 0x00;
const VIAL_DEFINITION_SIZE: u8 = 0x01;
const VIAL_DEFINITION: u8 = 0x02;
const VIAL_GET_ENCODER: u8 = 0x03;
const VIAL_SET_ENCODER: u8 = 0x04;
const VIAL_UNLOCK_STATUS: u8 = 0x05;
const VIAL_UNLOCK_START: u8 = 0x06;
const VIAL_UNLOCK_POLL: u8 = 0x07;
const VIAL_LOCK: u8 = 0x08;
const VIAL_GET_SETTING: u8 = 0x0A;
const VIAL_SET_SETTING: u8 = 0x0B;
const VIAL_ENTRY: u8 = 0x0D;

const ENTRY_COUNTS: u8 = 0x00;
const ENTRY_GET_TAP_DANCE: u8 = 0x01;
const ENTRY_SET_TAP_DANCE: u8 = 0x02;
const ENTRY_GET_COMBO: u8 = 0x03;
const ENTRY_SET_COMBO: u8 = 0x04;
const ENTRY_GET_KEY_OVERRIDE: u8 = 0x05;
const ENTRY_SET_KEY_OVERRIDE: u8 = 0x06;

const LIGHT_BRIGHTNESS: u8 = 0x80;
const LIGHT_EFFECT: u8 = 0x81;
const LIGHT_SPEED: u8 = 0x82;
const LIGHT_COLOR: u8 = 0x83;

const SCREENS: u8 = 0x40;
const SCREEN_INFO: u8 = 0;
const SCREEN_CHUNK: u8 = 1;
const SCREEN_BEGIN: u8 = 3;
const SCREEN_STORE: u8 = 4;
const SCREEN_FINISH: u8 = 5;
const SCREEN_ERASE: u8 = 6;
const SCREEN_SETTINGS: u8 = 7;
const SCREEN_VALUE: u8 = 8;
const SCREEN_ANIMATION: u8 = 9;
const SCREEN_FOLLOW: u8 = 10;
const RIGHT_HALF: u8 = 0x80;

pub trait Transport: Send {
    fn exchange(&mut self, request: &Packet) -> Result<Packet, DeviceError>;

    fn identity(&self) -> Option<UsbIdentity> {
        None
    }
}

struct Capped(Vec<u8>);

impl Write for Capped {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.0.len() + bytes.len() > MAX_DEFINITION_TEXT {
            return Err(io::Error::other("the definition is too large"));
        }
        self.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub struct VialKeyboard<T> {
    transport: T,
}

impl<T: Transport> VialKeyboard<T> {
    pub fn new(transport: T) -> Self {
        Self { transport }
    }

    fn send(&mut self, payload: &[u8]) -> Result<Packet, DeviceError> {
        let mut request = [0; PACKET_SIZE];
        request[..payload.len()].copy_from_slice(payload);
        self.transport.exchange(&request)
    }

    fn via(&mut self, payload: &[u8], name: &'static str) -> Result<Packet, DeviceError> {
        let response = self.send(payload)?;
        if response[0] != payload[0] {
            return Err(DeviceError::Protocol(name));
        }
        Ok(response)
    }

    fn read_buffer(
        &mut self,
        command: u8,
        size: usize,
        name: &'static str,
    ) -> Result<Vec<u8>, DeviceError> {
        let mut buffer = Vec::with_capacity(size);
        while buffer.len() < size {
            let length = CHUNK_SIZE.min(size - buffer.len());
            let [high, low] = (buffer.len() as u16).to_be_bytes();
            let response = self.via(&[command, high, low, length as u8], name)?;
            buffer.extend(&response[4..4 + length]);
        }
        Ok(buffer)
    }

    fn definition(&mut self) -> Result<Definition, DeviceError> {
        let broken = DeviceError::Protocol("definition");
        let response = self.send(&[VIAL, VIAL_DEFINITION_SIZE])?;
        let size =
            u32::from_le_bytes([response[0], response[1], response[2], response[3]]) as usize;
        if size == 0 || size > MAX_DEFINITION_SIZE {
            return Err(broken);
        }
        let mut compressed = Vec::with_capacity(size + PACKET_SIZE);
        let mut page = 0_u16;
        while compressed.len() < size {
            let [low, high] = page.to_le_bytes();
            compressed.extend(self.send(&[VIAL, VIAL_DEFINITION, low, high])?);
            page += 1;
        }
        compressed.truncate(size);
        let mut json = Capped(Vec::new());
        lzma_rs::xz_decompress(&mut compressed.as_slice(), &mut json).map_err(|_| broken)?;
        serde_json::from_slice(&json.0)
            .ok()
            .and_then(|value| Definition::parse(&value).ok())
            .ok_or(DeviceError::Protocol("definition"))
    }

    fn entry(&mut self, operation: u8, index: u8) -> Result<[u16; 5], DeviceError> {
        let response = self.send(&[VIAL, VIAL_ENTRY, operation, index])?;
        if response[0] != 0 {
            return Err(DeviceError::Protocol("dynamic entry"));
        }
        Ok(std::array::from_fn(|field| {
            u16::from_le_bytes([response[1 + field * 2], response[2 + field * 2]])
        }))
    }

    fn write_entry(
        &mut self,
        operation: u8,
        index: u8,
        fields: [u16; 5],
    ) -> Result<(), DeviceError> {
        let mut payload = vec![VIAL, VIAL_ENTRY, operation, index];
        payload.extend(fields.iter().flat_map(|field| field.to_le_bytes()));
        match self.send(&payload)?[0] {
            0 => Ok(()),
            _ => Err(DeviceError::Protocol("dynamic entry")),
        }
    }
}

impl<T: Transport> Keyboard for VialKeyboard<T> {
    fn info(&mut self) -> Result<DeviceInfo, DeviceError> {
        let via = self.via(&[GET_PROTOCOL], "protocol version")?;
        let id = self.send(&[VIAL, VIAL_ID])?;
        let vial_protocol = u32::from_le_bytes([id[0], id[1], id[2], id[3]]);
        if vial_protocol != SUPPORTED_VIAL_PROTOCOL {
            return Err(DeviceError::Unsupported(vial_protocol));
        }
        let uid = id[4..12]
            .iter()
            .fold(0, |uid, byte| (uid << 8) | u64::from(*byte));
        let layers = self.via(&[LAYER_COUNT], "layer count")?[1];
        let macro_count = self.via(&[MACRO_COUNT], "macro count")?[1];
        let capacity = self.via(&[MACRO_CAPACITY], "macro capacity")?;
        let entries = self.send(&[VIAL, VIAL_ENTRY, ENTRY_COUNTS])?;
        Ok(DeviceInfo {
            usb: self.transport.identity(),
            definition: self.definition()?,
            uid,
            vial_protocol,
            via_protocol: u16::from_be_bytes([via[1], via[2]]),
            layers,
            macro_count,
            macro_capacity: u16::from_be_bytes([capacity[1], capacity[2]]),
            tap_dance_count: entries[0],
            combo_count: entries[1],
            key_override_count: entries[2],
        })
    }

    fn read_keymap(
        &mut self,
        layers: u8,
        rows: u8,
        cols: u8,
    ) -> Result<Vec<Vec<Keycode>>, DeviceError> {
        let per_layer = rows as usize * cols as usize;
        let buffer = self.read_buffer(GET_KEYMAP, layers as usize * per_layer * 2, "keymap")?;
        Ok(buffer
            .chunks_exact(per_layer * 2)
            .map(|layer| {
                layer
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|code| Keycode(u16::from_be_bytes([code[0], code[1]])))
                    .collect()
            })
            .collect())
    }

    fn read_key(&mut self, layer: u8, row: u8, col: u8) -> Result<Keycode, DeviceError> {
        let response = self.via(&[GET_KEYCODE, layer, row, col], "key")?;
        Ok(Keycode(u16::from_be_bytes([response[4], response[5]])))
    }

    fn write_key(&mut self, layer: u8, row: u8, col: u8, code: Keycode) -> Result<(), DeviceError> {
        let [high, low] = code.0.to_be_bytes();
        self.via(&[SET_KEYCODE, layer, row, col, high, low], "key")?;
        Ok(())
    }

    fn read_encoder(&mut self, layer: u8, index: u8) -> Result<[Keycode; 2], DeviceError> {
        let response = self.send(&[VIAL, VIAL_GET_ENCODER, layer, index])?;
        Ok([
            Keycode(u16::from_be_bytes([response[0], response[1]])),
            Keycode(u16::from_be_bytes([response[2], response[3]])),
        ])
    }

    fn write_encoder(
        &mut self,
        layer: u8,
        index: u8,
        clockwise: bool,
        code: Keycode,
    ) -> Result<(), DeviceError> {
        let [high, low] = code.0.to_be_bytes();
        self.send(&[
            VIAL,
            VIAL_SET_ENCODER,
            layer,
            index,
            clockwise as u8,
            high,
            low,
        ])?;
        Ok(())
    }

    fn read_macros(&mut self, capacity: u16) -> Result<Vec<u8>, DeviceError> {
        self.read_buffer(GET_MACROS, capacity as usize, "macros")
    }

    fn write_macros(&mut self, offset: u16, bytes: &[u8]) -> Result<(), DeviceError> {
        for (chunk_index, chunk) in bytes.chunks(CHUNK_SIZE).enumerate() {
            let [high, low] = (offset + (chunk_index * CHUNK_SIZE) as u16).to_be_bytes();
            let mut payload = vec![SET_MACROS, high, low, chunk.len() as u8];
            payload.extend(chunk);
            self.via(&payload, "macros")?;
        }
        Ok(())
    }

    fn read_tap_dance(&mut self, index: u8) -> Result<TapDance, DeviceError> {
        let fields = self.entry(ENTRY_GET_TAP_DANCE, index)?;
        Ok(TapDance {
            on_tap: Keycode(fields[0]),
            on_hold: Keycode(fields[1]),
            on_double_tap: Keycode(fields[2]),
            on_tap_hold: Keycode(fields[3]),
            tapping_term: fields[4],
        })
    }

    fn write_tap_dance(&mut self, index: u8, value: &TapDance) -> Result<(), DeviceError> {
        let fields = [
            value.on_tap.0,
            value.on_hold.0,
            value.on_double_tap.0,
            value.on_tap_hold.0,
            value.tapping_term,
        ];
        self.write_entry(ENTRY_SET_TAP_DANCE, index, fields)
    }

    fn read_combo(&mut self, index: u8) -> Result<Combo, DeviceError> {
        let fields = self.entry(ENTRY_GET_COMBO, index)?;
        Ok(Combo {
            inputs: std::array::from_fn(|input| Keycode(fields[input])),
            output: Keycode(fields[4]),
        })
    }

    fn write_combo(&mut self, index: u8, value: &Combo) -> Result<(), DeviceError> {
        let [first, second, third, fourth] = value.inputs.map(|code| code.0);
        self.write_entry(
            ENTRY_SET_COMBO,
            index,
            [first, second, third, fourth, value.output.0],
        )
    }

    fn read_key_override(&mut self, index: u8) -> Result<KeyOverride, DeviceError> {
        let response = self.send(&[VIAL, VIAL_ENTRY, ENTRY_GET_KEY_OVERRIDE, index])?;
        if response[0] != 0 {
            return Err(DeviceError::Protocol("key_override"));
        }
        Ok(KeyOverride {
            trigger: Keycode(u16::from_le_bytes([response[1], response[2]])),
            replacement: Keycode(u16::from_le_bytes([response[3], response[4]])),
            layers: u16::from_le_bytes([response[5], response[6]]),
            trigger_mods: response[7],
            negative_mod_mask: response[8],
            suppressed_mods: response[9],
            options: response[10],
        })
    }

    fn write_key_override(&mut self, index: u8, value: &KeyOverride) -> Result<(), DeviceError> {
        let [t0, t1] = value.trigger.0.to_le_bytes();
        let [r0, r1] = value.replacement.0.to_le_bytes();
        let [l0, l1] = value.layers.to_le_bytes();
        let response = self.send(&[
            VIAL,
            VIAL_ENTRY,
            ENTRY_SET_KEY_OVERRIDE,
            index,
            t0,
            t1,
            r0,
            r1,
            l0,
            l1,
            value.trigger_mods,
            value.negative_mod_mask,
            value.suppressed_mods,
            value.options,
        ])?;
        if response[0] != 0 {
            return Err(DeviceError::Protocol("key_override"));
        }
        Ok(())
    }

    fn read_lighting(&mut self) -> Result<Lighting, DeviceError> {
        let brightness = self.via(&[GET_LIGHTING, LIGHT_BRIGHTNESS], "lighting")?[2];
        let effect = self.via(&[GET_LIGHTING, LIGHT_EFFECT], "lighting")?[2];
        let speed = self.via(&[GET_LIGHTING, LIGHT_SPEED], "lighting")?[2];
        let color = self.via(&[GET_LIGHTING, LIGHT_COLOR], "lighting")?;
        Ok(Lighting {
            brightness,
            effect,
            speed,
            hue: color[2],
            saturation: color[3],
        })
    }

    fn preview_lighting(&mut self, value: &Lighting) -> Result<(), DeviceError> {
        self.via(&[SET_LIGHTING, LIGHT_EFFECT, value.effect], "lighting")?;
        self.via(&[SET_LIGHTING, LIGHT_SPEED, value.speed], "lighting")?;
        self.via(
            &[SET_LIGHTING, LIGHT_COLOR, value.hue, value.saturation],
            "lighting",
        )?;
        self.via(
            &[SET_LIGHTING, LIGHT_BRIGHTNESS, value.brightness],
            "lighting",
        )?;
        Ok(())
    }

    fn save_lighting(&mut self) -> Result<(), DeviceError> {
        self.via(&[SAVE_LIGHTING], "lighting")?;
        Ok(())
    }

    fn read_setting(&mut self, id: u16, width: usize) -> Result<Option<u16>, DeviceError> {
        let [low, high] = id.to_le_bytes();
        let response = self.send(&[VIAL, VIAL_GET_SETTING, low, high])?;
        if response[0] != 0 {
            return Ok(None);
        }
        let upper = if width > 1 { response[2] } else { 0 };
        Ok(Some(u16::from_le_bytes([response[1], upper])))
    }

    fn write_setting(&mut self, id: u16, width: usize, value: u16) -> Result<(), DeviceError> {
        let mut payload = vec![VIAL, VIAL_SET_SETTING];
        payload.extend(id.to_le_bytes());
        payload.extend(&value.to_le_bytes()[..width.min(2)]);
        match self.send(&payload)?[0] {
            0 => Ok(()),
            _ => Err(DeviceError::Protocol("setting")),
        }
    }

    fn unlock_status(&mut self) -> Result<UnlockStatus, DeviceError> {
        let response = self.send(&[VIAL, VIAL_UNLOCK_STATUS])?;
        Ok(UnlockStatus {
            unlocked: response[0] == 1,
            in_progress: response[1] == 1,
            keys: response[2..]
                .as_chunks::<2>()
                .0
                .iter()
                .take_while(|key| key[0] != 0xFF)
                .map(|key| (key[0], key[1]))
                .collect(),
        })
    }

    fn start_unlock(&mut self) -> Result<(), DeviceError> {
        self.send(&[VIAL, VIAL_UNLOCK_START]).map(|_| ())
    }

    fn poll_unlock(&mut self) -> Result<UnlockProgress, DeviceError> {
        let response = self.send(&[VIAL, VIAL_UNLOCK_POLL])?;
        Ok(UnlockProgress {
            unlocked: response[0] == 1,
            remaining: response[2],
        })
    }

    fn lock(&mut self) -> Result<(), DeviceError> {
        self.send(&[VIAL, VIAL_LOCK]).map(|_| ())
    }

    fn pressed_keys(&mut self, rows: u8, cols: u8) -> Result<Vec<(u8, u8)>, DeviceError> {
        let width = usize::from(cols) / 8 + 1;
        if width * usize::from(rows) > CHUNK_SIZE {
            return Err(DeviceError::Protocol("pressed keys"));
        }
        let response = self.via(&[GET_VALUE, PRESSED_KEYS], "pressed keys")?;
        let states = response[2..].chunks(width).take(usize::from(rows));
        Ok((0..rows)
            .zip(states)
            .flat_map(|(row, state)| {
                (0..cols)
                    .filter(move |col| {
                        let byte = state[width - 1 - usize::from(col / 8)];
                        byte >> (col % 8) & 1 == 1
                    })
                    .map(move |col| (row, col))
            })
            .collect())
    }

    fn screen(
        &mut self,
        side: Side,
        request: ScreenRequest,
    ) -> Result<Option<ScreenStatus>, DeviceError> {
        let half = match side {
            Side::Left => 0,
            Side::Right => RIGHT_HALF,
        };
        let mut payload = vec![SCREENS, SCREEN_INFO, half];
        match request {
            ScreenRequest::Info => {}
            ScreenRequest::Animation => payload[1] = SCREEN_ANIMATION,
            ScreenRequest::Follow { layer } => {
                payload[1] = SCREEN_FOLLOW;
                payload[2] = layer;
            }
            ScreenRequest::Chunk { index, bytes } => {
                payload[1] = SCREEN_CHUNK;
                payload[2] |= index;
                payload.extend(bytes);
            }
            ScreenRequest::Begin { frames, rate } => {
                payload[1] = SCREEN_BEGIN;
                payload.extend(frames.to_le_bytes());
                payload.push(rate);
            }
            ScreenRequest::Store { index } => {
                payload[1] = SCREEN_STORE;
                payload.extend(index.to_le_bytes());
            }
            ScreenRequest::Finish { checksum } => {
                payload[1] = SCREEN_FINISH;
                payload.extend([0; 3]);
                payload.extend(checksum.to_le_bytes());
            }
            ScreenRequest::Erase => payload[1] = SCREEN_ERASE,
            ScreenRequest::Settings { checksum } => {
                payload[1] = SCREEN_SETTINGS;
                payload.extend([0; 3]);
                payload.extend(checksum.to_le_bytes());
            }
            ScreenRequest::Value { slot, text } => {
                payload[1] = SCREEN_VALUE;
                payload[2] |= slot;
                payload.extend(text);
            }
        }
        let response = self.send(&payload)?;
        if response[0] != SCREENS {
            return Ok(None);
        }
        let result = match response[3] {
            0 => ScreenResult::Done,
            1 => ScreenResult::Busy,
            2 => ScreenResult::Rejected,
            3 => ScreenResult::Unreachable,
            4 => ScreenResult::Corrupted,
            _ => return Err(DeviceError::Protocol("screens")),
        };
        Ok(Some(ScreenStatus {
            result,
            version: response[4],
            frames: u16::from_le_bytes([response[5], response[6]]),
            rate: response[7],
            received: u16::from_le_bytes([response[8], response[9]]),
            expected: u16::from_le_bytes([response[10], response[11]]),
            expected_rate: response[12],
            checksum: u32::from_le_bytes([response[13], response[14], response[15], response[16]]),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::simulator::Simulator;
    use std::collections::VecDeque;

    #[derive(Default)]
    struct Script {
        steps: VecDeque<(Vec<u8>, Vec<u8>)>,
    }

    impl Transport for Script {
        fn exchange(&mut self, request: &Packet) -> Result<Packet, DeviceError> {
            let (expected, answer) = self.steps.pop_front().expect("unexpected request");
            assert_eq!(&request[..expected.len()], expected);
            assert!(request[expected.len()..].iter().all(|byte| *byte == 0));
            let mut response = [0; PACKET_SIZE];
            response[..answer.len()].copy_from_slice(&answer);
            Ok(response)
        }
    }

    fn keyboard(steps: &[(&[u8], &[u8])]) -> VialKeyboard<Script> {
        VialKeyboard::new(Script {
            steps: steps
                .iter()
                .map(|(request, answer)| (request.to_vec(), answer.to_vec()))
                .collect(),
        })
    }

    #[test]
    fn pressed_keys_are_only_told_while_unlocked() {
        let simulator = Simulator::default();
        let mut keyboard = VialKeyboard::new(simulator.clone());
        simulator.firmware().pressed = vec![(0, 0), (0, 5), (7, 3)];
        assert_eq!(keyboard.pressed_keys(10, 6).unwrap(), []);
        simulator.firmware().unlocked = true;
        assert_eq!(
            keyboard.pressed_keys(10, 6).unwrap(),
            [(0, 0), (0, 5), (7, 3)]
        );
        assert!(keyboard.pressed_keys(15, 16).is_err());
    }

    #[test]
    fn keys_travel_in_big_endian() {
        let mut device = keyboard(&[
            (&[0x05, 1, 2, 3, 0x52, 0x21], &[0x05]),
            (&[0x04, 1, 2, 3], &[0x04, 1, 2, 3, 0x52, 0x21]),
        ]);
        device.write_key(1, 2, 3, Keycode(0x5221)).unwrap();
        assert_eq!(device.read_key(1, 2, 3).unwrap(), Keycode(0x5221));
    }

    #[test]
    fn keymap_is_read_in_chunks() {
        let mut first = vec![0x12, 0, 0, 28];
        first.extend((1..=14).flat_map(|code| [0, code]));
        let mut device = keyboard(&[
            (&[0x12, 0, 0, 28], &first),
            (&[0x12, 0, 28, 4], &[0x12, 0, 28, 4, 0, 15, 0x52, 0x20]),
        ]);
        let keymap = device.read_keymap(2, 2, 4).unwrap();
        assert_eq!(keymap.len(), 2);
        assert_eq!(keymap[0][0], Keycode(1));
        assert_eq!(keymap[1][6..], [Keycode(15), Keycode(0x5220)]);
    }

    #[test]
    fn combos_travel_in_little_endian() {
        let combo = Combo {
            inputs: [Keycode(4), Keycode(5), Keycode(0), Keycode(0)],
            output: Keycode(0x5221),
        };
        let wire = [4, 0, 5, 0, 0, 0, 0, 0, 0x21, 0x52];
        let mut write = vec![0xFE, 0x0D, 0x04, 7];
        write.extend(wire);
        let mut answer = vec![0];
        answer.extend(wire);
        let mut device = keyboard(&[(&write, &[0]), (&[0xFE, 0x0D, 0x03, 7], &answer)]);
        device.write_combo(7, &combo).unwrap();
        assert_eq!(device.read_combo(7).unwrap(), combo);
    }

    #[test]
    fn unhandled_commands_are_errors() {
        let mut device = keyboard(&[(&[0x04, 0, 0, 0], &[0xFF])]);
        assert!(matches!(
            device.read_key(0, 0, 0),
            Err(DeviceError::Protocol("key"))
        ));
    }

    #[test]
    fn unlock_status_lists_the_keys_to_hold() {
        let mut answer = vec![0, 0, 0, 0, 5, 0, 3, 0, 8, 0];
        answer.resize(PACKET_SIZE, 0xFF);
        let mut device = keyboard(&[(&[0xFE, 0x05], &answer)]);
        assert_eq!(
            device.unlock_status().unwrap(),
            UnlockStatus {
                unlocked: false,
                in_progress: false,
                keys: vec![(0, 0), (5, 0), (3, 0), (8, 0)],
            }
        );
    }

    #[test]
    fn reads_the_real_sofle_definition() {
        let compressed = include_bytes!("../../tests/fixtures/sofle_definition.json.xz");
        let mut steps = vec![(
            vec![0xFE, 0x01],
            (compressed.len() as u32).to_le_bytes().to_vec(),
        )];
        for (page, chunk) in compressed.chunks(PACKET_SIZE).enumerate() {
            let request = match page {
                0 => vec![0xFE, 0x02],
                page => vec![0xFE, 0x02, page as u8],
            };
            steps.push((request, chunk.to_vec()));
        }
        let mut device = VialKeyboard::new(Script {
            steps: steps.into(),
        });
        let definition = device.definition().unwrap();
        assert_eq!((definition.rows, definition.cols), (10, 6));
        assert_eq!(definition.encoder_count(), 2);
        assert_eq!(definition.placements.len(), 60 + 4);
    }
}
