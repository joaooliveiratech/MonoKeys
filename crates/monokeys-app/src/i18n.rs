use crate::texts::TEXTS;
use gpui::SharedString;
use monokeys_core::adapters::preferences::Language;
use std::{
    collections::HashMap,
    sync::{
        LazyLock,
        atomic::{AtomicU8, Ordering},
    },
};

type Row = (&'static str, &'static str, &'static str);

static LANGUAGE: AtomicU8 = AtomicU8::new(0);
static EXACT: LazyLock<HashMap<&'static str, &'static Row>> =
    LazyLock::new(|| TEXTS.iter().map(|row| (row.0, row)).collect());
static PATTERNS: LazyLock<Vec<&'static Row>> = LazyLock::new(|| {
    let mut rows: Vec<_> = TEXTS.iter().filter(|row| row.0.contains("{}")).collect();
    rows.sort_by_key(|row| std::cmp::Reverse(row.0.len()));
    rows
});

#[cfg(debug_assertions)]
static MISSING: std::sync::Mutex<std::collections::BTreeSet<String>> =
    std::sync::Mutex::new(std::collections::BTreeSet::new());

pub fn set_language(language: Language) {
    LANGUAGE.store(language as u8, Ordering::Relaxed);
}

pub fn language() -> Language {
    Language::ALL[usize::from(LANGUAGE.load(Ordering::Relaxed))]
}

#[cfg(debug_assertions)]
pub fn missing() -> Vec<String> {
    MISSING.lock().unwrap().iter().cloned().collect()
}

fn values<'a>(pattern: &str, text: &'a str) -> Option<Vec<&'a str>> {
    let mut pieces = pattern.split("{}");
    let mut rest = text.strip_prefix(pieces.next()?)?;
    let mut values = Vec::new();
    let mut pieces = pieces.peekable();
    while let Some(piece) = pieces.next() {
        let end = match pieces.peek() {
            Some(_) => rest.find(piece)?,
            None => rest.len().checked_sub(piece.len())?,
        };
        if !rest.is_char_boundary(end) || !rest[end..].starts_with(piece) {
            return None;
        }
        values.push(&rest[..end]);
        rest = &rest[end + piece.len()..];
    }
    Some(values)
}

fn fill(pattern: &str, values: &[&str], language: Language) -> String {
    let mut values = values.iter();
    let mut filled = String::new();
    for (index, piece) in pattern.split("{}").enumerate() {
        if index > 0
            && let Some(value) = values.next()
        {
            match translate(value, language) {
                Some(translated) => filled.push_str(&translated),
                None => filled.push_str(value),
            }
        }
        filled.push_str(piece);
    }
    filled
}

fn translate(text: &str, language: Language) -> Option<SharedString> {
    let pick = |row: &Row| match language {
        Language::English => row.0,
        Language::Portuguese => row.1,
        Language::Spanish => row.2,
    };
    if let Some(row) = EXACT.get(text) {
        return Some(pick(row).into());
    }
    PATTERNS.iter().find_map(|row| {
        let values = values(row.0, text)?;
        Some(fill(pick(row), &values, language).into())
    })
}

pub fn t(text: impl Into<SharedString>) -> SharedString {
    let text = text.into();
    if cfg!(not(debug_assertions)) && language() == Language::English {
        return text;
    }
    let translated = translate(&text, language());
    #[cfg(debug_assertions)]
    if translated.is_none() && text.chars().filter(char::is_ascii_alphabetic).count() > 1 {
        MISSING.lock().unwrap().insert(text.to_string());
    }
    translated.unwrap_or(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_translation_keeps_the_values() {
        assert_eq!(EXACT.len(), TEXTS.len());
        for (english, portuguese, spanish) in TEXTS {
            for translated in [portuguese, spanish] {
                assert!(!translated.trim().is_empty(), "{english}");
                let count = |text: &str| text.matches("{}").count();
                assert_eq!(count(english), count(translated), "{english}");
            }
        }
    }

    #[test]
    fn translates_values_inside_sentences() {
        let portuguese = |text| translate(text, Language::Portuguese).unwrap();
        assert_eq!(
            portuguese("The left half is ready."),
            "A metade esquerda está pronta."
        );
        assert_eq!(
            portuguese("Layer 2 · key 1,3 becomes Q"),
            "Camada 2 · tecla 1,3 vira Q"
        );
        assert_eq!(translate("Nothing like this", Language::Spanish), None);
        assert_eq!(
            translate("The left half is ready.", Language::English).unwrap(),
            "The left half is ready."
        );
    }
}
