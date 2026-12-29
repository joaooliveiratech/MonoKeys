use super::screen::{Area, Bitmap, CHUNK_BYTES, FRAME_BYTES, SCREEN_HEIGHT};
use serde::{Deserialize, Serialize};

pub const COLUMNS: usize = 5;
pub const ROWS: usize = 16;
pub const LAYER_NAMES: usize = 16;
const FIRST_LAYER_NAMES: usize = 4;
pub const MESSAGE_LENGTH: usize = 15;
pub const HOST_SLOTS: usize = 8;
pub const SETTINGS_BYTES: usize = 1 + ROWS * COLUMNS + LAYER_NAMES * COLUMNS + 2 + 2;
pub const FLAG_INVERT: u8 = 0x01;
pub const FLAG_BURN_IN: u8 = 0x02;

const GLYPHS: &[u8] = include_bytes!("font.bin");
const GLYPH_WIDTH: usize = 6;
const TEXT_GAP: usize = 4;
const TEXT_LEFT: usize = 1;
const LAYER_FIELD: u8 = 0x80;
const SPEED_FIELD: u8 = 0x81;
const CAPS_FIELD: u8 = 0x82;
const MODS_FIELD: u8 = 0x83;
const BATTERY_FIELD: u8 = 0x90;
const CLOCK_FIELD: u8 = 0x91;
const PLAYING_FIELD: u8 = 0x92;
const MIC_FIELD: u8 = 0x93;
const POMODORO_FIELD: u8 = 0x94;
const VOLUME_FIELD: u8 = 0x95;
const CPU_FIELD: u8 = 0x96;
const STATUS_FIELD: u8 = 0x97;

pub type Text = [u8; COLUMNS];
pub type Cells = [Text; ROWS];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Motion {
    #[default]
    Always,
    Typing,
    WpmSpeed,
    Reactive,
}

impl Motion {
    pub const ALL: [Motion; 4] = [
        Motion::Always,
        Motion::Typing,
        Motion::WpmSpeed,
        Motion::Reactive,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Motion::Always => "Always",
            Motion::Typing => "Only while typing",
            Motion::WpmSpeed => "Speed by WPM",
            Motion::Reactive => "Step on keypress",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Item {
    Layer,
    CapsLock,
    Modifiers,
    Speed,
    Battery,
    Clock,
    NowPlaying,
    Mic,
    Pomodoro,
    Volume,
    Cpu,
    Status,
    Message,
}

impl Item {
    pub const ALL: [Item; 13] = [
        Item::Layer,
        Item::CapsLock,
        Item::Modifiers,
        Item::Speed,
        Item::Battery,
        Item::Clock,
        Item::NowPlaying,
        Item::Mic,
        Item::Pomodoro,
        Item::Volume,
        Item::Cpu,
        Item::Status,
        Item::Message,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Item::Layer => "Layer",
            Item::CapsLock => "Caps Lock",
            Item::Modifiers => "Modifiers",
            Item::Speed => "Typing speed",
            Item::Battery => "Mac battery",
            Item::Clock => "Clock",
            Item::NowPlaying => "Now playing",
            Item::Mic => "Mic / Meeting",
            Item::Pomodoro => "Pomodoro",
            Item::Volume => "Volume",
            Item::Cpu => "CPU load",
            Item::Status => "System status",
            Item::Message => "Message",
        }
    }

    pub fn needs_the_mac(self) -> bool {
        matches!(
            self,
            Item::Battery
                | Item::Clock
                | Item::NowPlaying
                | Item::Mic
                | Item::Pomodoro
                | Item::Volume
                | Item::Cpu
                | Item::Status
        )
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Place {
    #[default]
    Top,
    Middle,
    Bottom,
}

impl Place {
    pub const ALL: [Place; 3] = [Place::Top, Place::Middle, Place::Bottom];

    pub fn title(self) -> &'static str {
        match self {
            Place::Top => "Top",
            Place::Middle => "Middle",
            Place::Bottom => "Bottom",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Caption {
    items: Vec<Item>,
    pub place: Place,
    message: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HostStatus {
    pub battery: Option<u8>,
    pub clock: String,
    pub now_playing: Option<String>,
    pub mic_active: bool,
    pub pomodoro: Option<String>,
    pub volume: Option<u8>,
    pub cpu_percent: Option<u8>,
    pub status: Option<String>,
}

impl HostStatus {
    pub fn texts(&self) -> [Text; HOST_SLOTS] {
        let battery = match self.battery {
            Some(percent) => format!("B{:>3}%", percent.min(100)),
            None => "B --%".into(),
        };
        let playing = self.now_playing.as_deref().unwrap_or("-----");
        let mic = if self.mic_active { "MIC *" } else { "     " };
        let pomodoro = self.pomodoro.as_deref().unwrap_or("25:00");
        let volume = match self.volume {
            Some(percent) => format!("V{:>3}%", percent.min(100)),
            None => "V --%".into(),
        };
        let cpu = match self.cpu_percent {
            Some(percent) => format!("C{:>3}%", percent.min(100)),
            None => "C --%".into(),
        };
        let status = self.status.as_deref().unwrap_or("OK   ");
        [
            padded(&battery),
            padded(&self.clock),
            padded(playing),
            padded(mic),
            padded(pomodoro),
            padded(&volume),
            padded(&cpu),
            padded(status),
        ]
    }
}

pub fn padded(text: &str) -> Text {
    let mut padded = [b' '; COLUMNS];
    for (cell, letter) in padded.iter_mut().zip(printable(text).bytes()) {
        *cell = letter;
    }
    padded
}

pub fn printable(text: &str) -> String {
    text.chars()
        .filter(|letter| (' '..='~').contains(letter))
        .collect()
}

pub fn default_layer_name(layer: usize) -> String {
    format!("L{layer}")
}

impl Caption {
    pub fn shows(&self, item: Item) -> bool {
        self.items.contains(&item)
    }

    pub fn toggle(&mut self, item: Item) {
        if self.shows(item) {
            self.items.retain(|shown| *shown != item);
        } else {
            self.items.push(item);
        }
    }

    pub fn items(&self) -> &[Item] {
        &self.items
    }

    pub fn show_only(&mut self, items: &[Item]) {
        self.items = items.to_vec();
    }

    pub fn raise(&mut self, item: Item) {
        if let Some(index) = self.items.iter().position(|shown| *shown == item)
            && index > 0
        {
            self.items.swap(index - 1, index);
        }
    }

    pub fn free_area(&self) -> Area {
        let cells = self.cells();
        let written = |row: &Text| row.iter().any(|cell| *cell != 0);
        let Some(first) = cells.iter().position(written) else {
            return Area::default();
        };
        let last = cells.iter().rposition(written).unwrap_or(first);
        let (above, below) = (first, ROWS - 1 - last);
        let gap = |rows: usize| (rows * 8).saturating_sub(TEXT_GAP);
        if below >= above {
            Area {
                top: SCREEN_HEIGHT - gap(below),
                height: gap(below),
            }
        } else {
            Area {
                top: 0,
                height: gap(above),
            }
        }
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    pub fn set_message(&mut self, message: &str) {
        self.message = printable(message).chars().take(MESSAGE_LENGTH).collect();
    }

    pub fn is_empty(&self) -> bool {
        self.cells().iter().flatten().all(|cell| *cell == 0)
    }

    pub fn needs_the_mac(&self) -> bool {
        self.items.iter().any(|item| item.needs_the_mac())
    }

    pub fn sanitized(mut self) -> Self {
        let mut seen = Vec::new();
        self.items.retain(|item| {
            let new = !seen.contains(item);
            seen.push(*item);
            new
        });
        let message = std::mem::take(&mut self.message);
        self.set_message(&message);
        self
    }

    fn rows(&self) -> Vec<Text> {
        let mut rows = Vec::new();
        for item in &self.items {
            let lines: Vec<Text> = match item {
                Item::Layer => vec![[LAYER_FIELD; COLUMNS]],
                Item::CapsLock => vec![[CAPS_FIELD; COLUMNS]],
                Item::Modifiers => vec![[MODS_FIELD; COLUMNS]],
                Item::Speed => vec![[b'W', b' ', SPEED_FIELD, SPEED_FIELD, SPEED_FIELD]],
                Item::Battery => vec![[BATTERY_FIELD; COLUMNS]],
                Item::Clock => vec![[CLOCK_FIELD; COLUMNS]],
                Item::NowPlaying => vec![[PLAYING_FIELD; COLUMNS]],
                Item::Mic => vec![[MIC_FIELD; COLUMNS]],
                Item::Pomodoro => vec![[POMODORO_FIELD; COLUMNS]],
                Item::Volume => vec![[VOLUME_FIELD; COLUMNS]],
                Item::Cpu => vec![[CPU_FIELD; COLUMNS]],
                Item::Status => vec![[STATUS_FIELD; COLUMNS]],
                Item::Message => self
                    .message
                    .as_bytes()
                    .chunks(COLUMNS)
                    .map(|line| std::array::from_fn(|column| *line.get(column).unwrap_or(&b' ')))
                    .collect(),
            };
            if !rows.is_empty() && !lines.is_empty() && rows.len() + 1 + lines.len() <= ROWS {
                rows.push([0; COLUMNS]);
            }
            for line in lines {
                if rows.len() < ROWS {
                    rows.push(line);
                }
            }
        }
        rows
    }

    pub fn cells(&self) -> Cells {
        let rows = self.rows();
        let free = ROWS - rows.len();
        let first = match self.place {
            Place::Top => 0,
            Place::Middle => free / 2,
            Place::Bottom => free,
        };
        let mut cells = [[0; COLUMNS]; ROWS];
        cells[first..first + rows.len()].copy_from_slice(&rows);
        cells
    }

    pub fn write_on(&self, bitmap: &mut Bitmap, sample: &Sample) {
        for (row, cells) in self.cells().iter().enumerate() {
            for (column, cell) in cells.iter().enumerate() {
                let field = cells
                    .iter()
                    .position(|other| other == cell)
                    .unwrap_or(column);
                let letter = match *cell {
                    0 => continue,
                    LAYER_FIELD => sample.layer[column],
                    CAPS_FIELD => b"CAPS "[column],
                    MODS_FIELD => b"G.CS "[column],
                    SPEED_FIELD => {
                        let text = format!("{:>3}", sample.wpm);
                        text.as_bytes()[column - field]
                    }
                    BATTERY_FIELD => sample.host[0][column],
                    CLOCK_FIELD => sample.host[1][column],
                    PLAYING_FIELD => sample.host[2][column],
                    MIC_FIELD => sample.host[3][column],
                    POMODORO_FIELD => sample.host[4][column],
                    VOLUME_FIELD => sample.host[5][column],
                    CPU_FIELD => sample.host[6][column],
                    STATUS_FIELD => sample.host[7][column],
                    letter => letter,
                };
                write_glyph(bitmap, row, column, letter);
            }
        }
    }
}

pub struct Sample {
    pub layer: Text,
    pub host: [Text; HOST_SLOTS],
    pub wpm: u8,
}

impl Default for Sample {
    fn default() -> Self {
        Self {
            layer: [b' '; COLUMNS],
            host: [[b' '; COLUMNS]; HOST_SLOTS],
            wpm: 72,
        }
    }
}

fn write_glyph(bitmap: &mut Bitmap, row: usize, column: usize, letter: u8) {
    let letter = if (b' '..=b'~').contains(&letter) {
        letter
    } else {
        b' '
    };
    let start = usize::from(letter - b' ') * GLYPH_WIDTH;
    for (x, bits) in GLYPHS[start..start + GLYPH_WIDTH].iter().enumerate() {
        for bit in 0..8 {
            let left = TEXT_LEFT + column * GLYPH_WIDTH + x;
            bitmap.set(left, row * 8 + bit, bits >> bit & 1 == 1);
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScreenSettings {
    pub motion: Motion,
    pub cells: Cells,
    pub layer_names: [Text; LAYER_NAMES],
    pub sleep_seconds: u16,
    pub brightness: u8,
    pub invert: bool,
    pub burn_in: bool,
}

impl ScreenSettings {
    pub fn has_text(&self) -> bool {
        self.cells.iter().flatten().any(|cell| *cell != 0)
    }

    pub fn is_plain(&self) -> bool {
        self.motion == Motion::Always
            && !self.has_text()
            && self.brightness == 255
            && !self.invert
            && !self.burn_in
    }

    pub fn uses_display_options(&self) -> bool {
        self.brightness != 255
            || self.invert
            || self.burn_in
            || matches!(self.motion, Motion::WpmSpeed | Motion::Reactive)
    }

    pub fn bytes(&self, version: u8) -> Vec<u8> {
        let names = if version > 2 {
            LAYER_NAMES
        } else {
            FIRST_LAYER_NAMES
        };
        let mut bytes = Vec::with_capacity(SETTINGS_BYTES);
        bytes.push(self.motion as u8);
        bytes.extend(self.cells.iter().flatten());
        bytes.extend(self.layer_names[..names].iter().flatten());
        if version > 3 {
            bytes.extend(self.sleep_seconds.to_le_bytes());
        }
        if version > 5 {
            bytes.push(self.brightness);
            let mut flags = 0u8;
            if self.invert {
                flags |= FLAG_INVERT;
            }
            if self.burn_in {
                flags |= FLAG_BURN_IN;
            }
            bytes.push(flags);
        }
        bytes
    }
}

const _: () = assert!(SETTINGS_BYTES <= FRAME_BYTES && COLUMNS <= CHUNK_BYTES);

#[cfg(test)]
mod tests {
    use super::*;

    fn caption(items: &[Item]) -> Caption {
        let mut caption = Caption::default();
        items.iter().for_each(|item| caption.toggle(*item));
        caption
    }

    #[test]
    fn every_item_fits_in_every_place() {
        for place in Place::ALL {
            let mut caption = caption(&Item::ALL);
            caption.place = place;
            caption.set_message("fifteen letters and more");
            assert_eq!(caption.message(), "fifteen letters");
            let used = caption.cells().iter().filter(|row| row[0] != 0).count();
            assert!((8..=ROWS).contains(&used));
        }
    }

    #[test]
    fn places_text_on_the_screen() {
        let mut caption = caption(&[Item::Clock]);
        for (place, row) in [(Place::Top, 0), (Place::Middle, 7), (Place::Bottom, 15)] {
            caption.place = place;
            assert_eq!(caption.cells()[row], [CLOCK_FIELD; COLUMNS]);
        }
    }

    #[test]
    fn the_free_area_is_the_larger_side_of_the_text() {
        let mut caption = caption(&[Item::Layer, Item::Clock]);
        assert_eq!(
            caption.free_area(),
            Area {
                top: 28,
                height: 100
            }
        );
        caption.place = Place::Bottom;
        assert_eq!(
            caption.free_area(),
            Area {
                top: 0,
                height: 100
            }
        );
        caption.show_only(&[]);
        assert_eq!(caption.free_area(), Area::default());
    }

    #[test]
    fn items_keep_the_chosen_order() {
        let mut caption = caption(&[Item::Layer, Item::Clock]);
        caption.raise(Item::Clock);
        caption.raise(Item::Clock);
        assert_eq!(caption.items(), [Item::Clock, Item::Layer]);
        assert_eq!(caption.cells()[0], [CLOCK_FIELD; COLUMNS]);
        caption.items.push(Item::Clock);
        assert_eq!(caption.sanitized().items(), [Item::Clock, Item::Layer]);
    }

    #[test]
    fn an_empty_message_draws_nothing() {
        let mut caption = caption(&[Item::Message]);
        assert!(caption.is_empty());
        caption.set_message("olá");
        assert_eq!(caption.message(), "ol");
        assert!(!caption.is_empty());
    }

    #[test]
    fn only_the_newest_firmware_receives_the_time_to_turn_off() {
        let settings = ScreenSettings {
            motion: Motion::Always,
            cells: [[0; COLUMNS]; ROWS],
            layer_names: [[b' '; COLUMNS]; LAYER_NAMES],
            sleep_seconds: 600,
            brightness: 200,
            invert: true,
            burn_in: false,
        };
        let lengths = [2, 3, 4, 6].map(|version| settings.bytes(version).len());
        assert_eq!(lengths, [101, 161, 163, 165]);
        assert_eq!(settings.bytes(4)[161..], [0x58, 0x02]);
        assert_eq!(settings.bytes(6)[163..], [200, FLAG_INVERT]);
    }

    #[test]
    fn the_mac_values_have_a_fixed_width() {
        let status = |battery| HostStatus {
            battery,
            clock: "09:05".into(),
            ..HostStatus::default()
        };
        assert_eq!(&status(Some(7)).texts()[..2], &[*b"B  7%", *b"09:05"]);
        assert_eq!(status(Some(100)).texts()[0], *b"B100%");
        assert_eq!(status(None).texts()[0], *b"B --%");
    }
}
