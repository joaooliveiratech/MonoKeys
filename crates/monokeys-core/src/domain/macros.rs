use super::keycode::Keycode;
use serde::{Deserialize, Serialize};
use thiserror::Error;

const PREFIX: u8 = 1;
const TAP: u8 = 1;
const DOWN: u8 = 2;
const UP: u8 = 3;
const DELAY: u8 = 4;
const EXTENDED_OFFSET: u8 = 4;
const MAX_DELAY_MS: u16 = 64_769;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MacroAction {
    Text(String),
    Tap(Keycode),
    Down(Keycode),
    Up(Keycode),
    Delay(u16),
    Raw(Vec<u8>),
}

pub type Macro = Vec<MacroAction>;

#[derive(Debug, Error, PartialEq)]
pub enum MacroError {
    #[error("macros use {used} bytes, but the keyboard has room for {capacity}")]
    TooLarge { used: usize, capacity: usize },
    #[error("macro text only accepts plain ASCII, found {0:?}")]
    UnsupportedCharacter(char),
}

pub fn encoded_size(macros: &[Macro]) -> Result<usize, MacroError> {
    macros
        .iter()
        .map(|actions| encode(actions).map(|bytes| bytes.len() + 1))
        .sum()
}

pub fn encode_all(macros: &[Macro], capacity: usize) -> Result<Vec<u8>, MacroError> {
    let mut buffer = Vec::with_capacity(capacity);
    for actions in macros {
        buffer.extend(encode(actions)?);
        buffer.push(0);
    }
    if buffer.len() > capacity {
        return Err(MacroError::TooLarge {
            used: buffer.len(),
            capacity,
        });
    }
    buffer.resize(capacity, 0);
    Ok(buffer)
}

pub fn decode_all(buffer: &[u8], count: usize) -> Vec<Macro> {
    let mut segments = buffer.split(|byte| *byte == 0);
    (0..count)
        .map(|_| decode(segments.next().unwrap_or_default()))
        .collect()
}

fn encode(actions: &[MacroAction]) -> Result<Vec<u8>, MacroError> {
    let mut bytes = Vec::new();
    for action in actions {
        match action {
            MacroAction::Text(text) => {
                for character in text.chars() {
                    if !(' '..='~').contains(&character) && !matches!(character, '\n' | '\t') {
                        return Err(MacroError::UnsupportedCharacter(character));
                    }
                    bytes.push(character as u8);
                }
            }
            MacroAction::Tap(code) => encode_key(&mut bytes, TAP, *code),
            MacroAction::Down(code) => encode_key(&mut bytes, DOWN, *code),
            MacroAction::Up(code) => encode_key(&mut bytes, UP, *code),
            MacroAction::Delay(ms) => {
                let ms = (*ms).min(MAX_DELAY_MS);
                bytes.extend([PREFIX, DELAY, (ms % 255) as u8 + 1, (ms / 255) as u8 + 1]);
            }
            MacroAction::Raw(raw) => bytes.extend(raw),
        }
    }
    Ok(bytes)
}

fn encode_key(bytes: &mut Vec<u8>, kind: u8, code: Keycode) {
    if code.is_none() {
        return;
    }
    if code.0 <= 0xFF {
        bytes.extend([PREFIX, kind, code.0 as u8]);
        return;
    }
    let value = if code.0 & 0xFF == 0 {
        0xFF00 | (code.0 >> 8)
    } else {
        code.0
    };
    let [low, high] = value.to_le_bytes();
    bytes.extend([PREFIX, kind + EXTENDED_OFFSET, low, high]);
}

fn decode(bytes: &[u8]) -> Macro {
    let mut actions = Vec::new();
    let mut text = String::new();
    let mut rest = bytes;
    while let Some((&first, tail)) = rest.split_first() {
        if first != PREFIX {
            text.push(char::from(first));
            rest = tail;
            continue;
        }
        if !text.is_empty() {
            actions.push(MacroAction::Text(std::mem::take(&mut text)));
        }
        let (action, consumed) = match rest {
            [_, kind @ TAP..=UP, code, ..] => (key_action(*kind, u16::from(*code)), 3),
            [_, DELAY, low, high, ..] => (
                MacroAction::Delay((u16::from(*low) - 1) + (u16::from(*high) - 1) * 255),
                4,
            ),
            [_, kind @ 5..=7, low, high, ..] => {
                let value = u16::from_le_bytes([*low, *high]);
                let code = if value & 0xFF00 == 0xFF00 {
                    (value & 0xFF) << 8
                } else {
                    value
                };
                (key_action(kind - EXTENDED_OFFSET, code), 4)
            }
            _ => (MacroAction::Raw(rest.to_vec()), rest.len()),
        };
        actions.push(action);
        rest = &rest[consumed..];
    }
    if !text.is_empty() {
        actions.push(MacroAction::Text(text));
    }
    actions
}

fn key_action(kind: u8, code: u16) -> MacroAction {
    match kind {
        TAP => MacroAction::Tap(Keycode(code)),
        DOWN => MacroAction::Down(Keycode(code)),
        _ => MacroAction::Up(Keycode(code)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_the_vial_wire_format() {
        let macros = vec![vec![
            MacroAction::Text("hi".into()),
            MacroAction::Down(Keycode(0xE3)),
            MacroAction::Tap(Keycode(0x06)),
            MacroAction::Up(Keycode(0xE3)),
            MacroAction::Delay(300),
            MacroAction::Tap(Keycode(0x5221)),
            MacroAction::Tap(Keycode(0x5700)),
        ]];
        let encoded = encode_all(&macros, 32).unwrap();
        let expected = [
            b'h', b'i', 1, 2, 0xE3, 1, 1, 0x06, 1, 3, 0xE3, 1, 4, 46, 2, 1, 5, 0x21, 0x52, 1, 5,
            0x57, 0xFF, 0,
        ];
        assert_eq!(&encoded[..expected.len()], expected);
        assert_eq!(encoded.len(), 32);
        assert_eq!(decode_all(&encoded, 1), macros);
    }

    #[test]
    fn missing_macros_decode_as_empty() {
        assert_eq!(
            decode_all(&[b'a', 0, 0, 0], 3),
            vec![vec![MacroAction::Text("a".into())], vec![], vec![]]
        );
    }

    #[test]
    fn truncated_commands_are_preserved() {
        assert_eq!(
            decode_all(&[b'a', 1, 4, 5, 0], 1),
            vec![vec![
                MacroAction::Text("a".into()),
                MacroAction::Raw(vec![1, 4, 5])
            ]]
        );
    }

    #[test]
    fn refuses_what_the_keyboard_cannot_store() {
        let text = |value: &str| vec![vec![MacroAction::Text(value.into())]];
        assert_eq!(
            encode_all(&text("abcd"), 4),
            Err(MacroError::TooLarge {
                used: 5,
                capacity: 4
            })
        );
        assert!(encode_all(&text("abc"), 4).is_ok());
        assert_eq!(
            encode_all(&text("ç"), 9),
            Err(MacroError::UnsupportedCharacter('ç'))
        );
    }
}
