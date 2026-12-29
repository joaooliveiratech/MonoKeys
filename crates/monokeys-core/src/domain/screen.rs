use super::caption::{
    Caption, LAYER_NAMES, Motion, ScreenSettings, Text, default_layer_name, padded, printable,
};
use serde::{Deserialize, Serialize};

pub const SCREEN_WIDTH: usize = 32;
pub const SCREEN_HEIGHT: usize = 128;
pub const FRAME_BYTES: usize = SCREEN_WIDTH * SCREEN_HEIGHT / 8;
pub const MAX_FRAMES: usize = 300;
pub const MAX_MILLIS: u32 = 20_000;
pub const FRAME_RATES: [u8; 4] = [10, 15, 20, 30];
pub const PARTS: [u8; 3] = [1, 2, 3];
pub const NEVER_SLEEP: u16 = 0;
pub const DEFAULT_SLEEP: u16 = 300;
const SLEEP_CHOICES: [u16; 10] = [15, 30, 60, 120, 300, 600, 900, 1800, 3600, NEVER_SLEEP];

const BAYER: [[u8; 8]; 8] = [
    [0, 32, 8, 40, 2, 34, 10, 42],
    [48, 16, 56, 24, 50, 18, 58, 26],
    [12, 44, 4, 36, 14, 46, 6, 38],
    [60, 28, 52, 20, 62, 30, 54, 22],
    [3, 35, 11, 43, 1, 33, 9, 41],
    [51, 19, 59, 27, 49, 17, 57, 25],
    [15, 47, 7, 39, 13, 45, 5, 37],
    [63, 31, 55, 23, 61, 29, 53, 21],
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side {
    Left,
    Right,
}

impl Side {
    pub const ALL: [Side; 2] = [Side::Left, Side::Right];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn title(self) -> &'static str {
        match self {
            Side::Left => "Left",
            Side::Right => "Right",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Arrangement {
    #[default]
    Separate,
    Mirror,
    Span,
}

impl Arrangement {
    pub const ALL: [Arrangement; 3] = [
        Arrangement::Separate,
        Arrangement::Mirror,
        Arrangement::Span,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Arrangement::Separate => "One each",
            Arrangement::Mirror => "Same on both",
            Arrangement::Span => "Across both",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Scaling {
    #[default]
    Fill,
    Fit,
    Actual,
}

impl Scaling {
    pub const ALL: [Scaling; 3] = [Scaling::Actual, Scaling::Fill, Scaling::Fit];

    pub fn title(self) -> &'static str {
        match self {
            Scaling::Actual => "Real size",
            Scaling::Fill => "Fill",
            Scaling::Fit => "Fit",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shading {
    #[default]
    Pattern,
    Smooth,
    Crisp,
}

impl Shading {
    pub const ALL: [Shading; 3] = [Shading::Pattern, Shading::Smooth, Shading::Crisp];

    pub fn title(self) -> &'static str {
        match self {
            Shading::Pattern => "Pattern",
            Shading::Smooth => "Smooth",
            Shading::Crisp => "Crisp",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub scaling: Scaling,
    pub zoom: f32,
    pub horizontal: f32,
    pub vertical: f32,
    pub quarter_turns: u8,
    pub part: u8,
    pub shading: Shading,
    pub brightness: f32,
    pub contrast: f32,
    pub inverted: bool,
    pub speed: f32,
    pub start: f32,
    pub end: f32,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            scaling: Scaling::Fill,
            zoom: 1.,
            horizontal: 0.,
            vertical: 0.,
            quarter_turns: 0,
            part: 1,
            shading: Shading::Pattern,
            brightness: 0.,
            contrast: 0.,
            inverted: false,
            speed: 1.,
            start: 0.,
            end: 1.,
        }
    }
}

impl Look {
    pub fn sanitized(self) -> Self {
        let within = |value: f32, low: f32, high: f32, fallback: f32| {
            if value.is_finite() {
                value.clamp(low, high)
            } else {
                fallback
            }
        };
        let start = within(self.start, 0., 1., 0.);
        Self {
            zoom: within(self.zoom, 1., 4., 1.),
            horizontal: within(self.horizontal, -1., 1., 0.),
            vertical: within(self.vertical, -1., 1., 0.),
            quarter_turns: self.quarter_turns % 4,
            part: self.part.clamp(1, 3),
            brightness: within(self.brightness, -1., 1., 0.),
            contrast: within(self.contrast, -1., 1., 0.),
            speed: within(self.speed, 0.25, 4., 1.),
            start,
            end: within(self.end, start, 1., 1.),
            ..self
        }
    }
}

pub const MIN_AREA: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Area {
    pub top: usize,
    pub height: usize,
}

impl Default for Area {
    fn default() -> Self {
        Self {
            top: 0,
            height: SCREEN_HEIGHT,
        }
    }
}

impl Area {
    pub fn sanitized(self) -> Self {
        let top = self.top.min(SCREEN_HEIGHT - MIN_AREA);
        Self {
            top,
            height: self.height.clamp(MIN_AREA, SCREEN_HEIGHT - top),
        }
    }

    fn shared_with(self, other: Self) -> Self {
        let top = self.top.max(other.top);
        let bottom = (self.top + self.height).min(other.top + other.height);
        if bottom >= top + MIN_AREA {
            Self {
                top,
                height: bottom - top,
            }
        } else {
            self
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Room {
    #[default]
    Whole,
    Free,
    Custom,
}

impl Room {
    pub const ALL: [Room; 3] = [Room::Whole, Room::Free, Room::Custom];

    pub fn title(self) -> &'static str {
        match self {
            Room::Whole => "Behind the text",
            Room::Free => "Beside the text",
            Room::Custom => "Custom",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Panel {
    pub room: Room,
    pub custom: Area,
    pub media: Option<Media>,
    pub look: Look,
    pub motion: Motion,
    pub caption: Caption,
    pub brightness: u8,
    pub invert: bool,
    pub burn_in: bool,
}

impl Default for Panel {
    fn default() -> Self {
        Self {
            room: Room::default(),
            custom: Area::default(),
            media: None,
            look: Look::default(),
            motion: Motion::default(),
            caption: Caption::default(),
            brightness: 255,
            invert: false,
            burn_in: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Media {
    pub name: String,
    pub stored: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Project {
    pub arrangement: Arrangement,
    pub frame_rate: u8,
    pub panels: [Panel; 2],
    pub started: bool,
    pub layer_names: Vec<String>,
    pub sleep_seconds: u16,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub layer_animations: std::collections::BTreeMap<u8, std::path::PathBuf>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub app_animations: std::collections::BTreeMap<String, std::path::PathBuf>,
}

impl Default for Project {
    fn default() -> Self {
        Self {
            arrangement: Arrangement::Separate,
            frame_rate: 15,
            panels: Default::default(),
            started: false,
            layer_names: vec![String::new(); LAYER_NAMES],
            sleep_seconds: DEFAULT_SLEEP,
            layer_animations: std::collections::BTreeMap::new(),
            app_animations: std::collections::BTreeMap::new(),
        }
    }
}

impl Panel {
    pub fn area(&self) -> Area {
        match self.room {
            Room::Whole => Area::default(),
            Room::Free => self.caption.free_area(),
            Room::Custom => self.custom,
        }
        .sanitized()
    }
}

impl Project {
    pub fn screens_per_picture(&self) -> usize {
        if self.arrangement == Arrangement::Span {
            2
        } else {
            1
        }
    }

    pub fn area(&self, side: Side) -> Area {
        let [left, right] = self.panels.each_ref().map(Panel::area);
        match (self.arrangement, side) {
            (Arrangement::Span, _) => left.shared_with(right),
            (_, Side::Left) => left,
            (_, Side::Right) => right,
        }
    }

    pub fn sanitized(mut self) -> Self {
        if !FRAME_RATES.contains(&self.frame_rate) {
            self.frame_rate = 15;
        }
        if !SLEEP_CHOICES.contains(&self.sleep_seconds) {
            self.sleep_seconds = DEFAULT_SLEEP;
        }
        for panel in &mut self.panels {
            panel.look = panel.look.sanitized();
            panel.custom = panel.custom.sanitized();
            panel.caption = std::mem::take(&mut panel.caption).sanitized();
            if panel.brightness == 0 {
                panel.brightness = 255;
            }
        }
        self.layer_names.resize(LAYER_NAMES, String::new());
        for layer in 0..LAYER_NAMES {
            let name = std::mem::take(&mut self.layer_names[layer]);
            self.name_layer(layer, &name);
        }
        self
    }

    pub fn change_sleep(&mut self, longer: bool) {
        let current = SLEEP_CHOICES
            .iter()
            .position(|seconds| *seconds == self.sleep_seconds)
            .unwrap_or_default();
        let next = if longer {
            (current + 1).min(SLEEP_CHOICES.len() - 1)
        } else {
            current.saturating_sub(1)
        };
        self.sleep_seconds = SLEEP_CHOICES[next];
    }

    pub fn name_layer(&mut self, layer: usize, name: &str) {
        self.layer_names[layer] = printable(name).chars().take(padded("").len()).collect();
    }

    pub fn layer_text(&self, layer: usize) -> Text {
        padded(self.layer_names[layer].trim())
    }

    pub fn has_layer_names(&self) -> bool {
        self.layer_names.iter().any(|name| !name.trim().is_empty())
    }

    pub fn number_layers(&mut self) {
        self.layer_names = (0..LAYER_NAMES).map(default_layer_name).collect();
    }

    pub fn clear_layer_names(&mut self) {
        self.layer_names = vec![String::new(); LAYER_NAMES];
    }

    pub fn settings(&self, side: Side) -> ScreenSettings {
        let panel = &self.panels[side.index()];
        ScreenSettings {
            motion: panel.motion,
            cells: panel.caption.cells(),
            layer_names: std::array::from_fn(|layer| self.layer_text(layer)),
            sleep_seconds: self.sleep_seconds,
            brightness: panel.brightness,
            invert: panel.invert,
            burn_in: panel.burn_in,
        }
    }

    pub fn needs_the_mac(&self) -> bool {
        self.panels
            .iter()
            .any(|panel| panel.caption.needs_the_mac())
    }
}

pub const CHUNK_BYTES: usize = 28;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenRequest {
    Info,
    Animation,
    Follow { layer: u8 },
    Chunk { index: u8, bytes: [u8; CHUNK_BYTES] },
    Begin { frames: u16, rate: u8 },
    Store { index: u16 },
    Finish { checksum: u32 },
    Erase,
    Settings { checksum: u32 },
    Value { slot: u8, text: Text },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenResult {
    Done,
    Busy,
    Rejected,
    Unreachable,
    Corrupted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenStatus {
    pub result: ScreenResult,
    pub version: u8,
    pub frames: u16,
    pub rate: u8,
    pub received: u16,
    pub expected: u16,
    pub expected_rate: u8,
    pub checksum: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub luma: Vec<u8>,
    pub millis: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Clip {
    pub pictures: Vec<Picture>,
}

impl Clip {
    pub fn spans_both_screens(&self) -> bool {
        self.pictures
            .first()
            .is_some_and(|picture| picture.width * 5 >= picture.height * 2)
    }

    pub fn preview(&self, elapsed: u32, look: &Look, screens: usize) -> Option<Bitmap> {
        let mut left = elapsed % self.millis().max(1);
        let picture = self.pictures.iter().find(|picture| {
            let current = left < picture.millis;
            left = left.saturating_sub(picture.millis);
            current
        })?;
        Some(draw(picture, look, SCREEN_WIDTH * screens, SCREEN_HEIGHT))
    }

    pub fn framing(&self, screens: usize) -> Look {
        let range = Range::of(self);
        let toned = range.look();
        let Some(light) = Light::of(self, &range).filter(|_| screens == 1) else {
            return toned;
        };
        let part = light.copies();
        let visible = (light.width * SCREEN_HEIGHT)
            .min(light.height * SCREEN_WIDTH)
            .div_ceil(SCREEN_HEIGHT);
        let (left, share) = brightest(&light.columns(), visible);
        let fraction = visible as f32 / light.width as f32;
        let cuts_subject = share < WHOLE_SUBJECT && share > fraction + EVEN_SCENE;
        if cuts_subject || fraction < SMALLEST_FRACTION {
            return Look {
                scaling: Scaling::Fit,
                part,
                ..toned
            };
        }
        let vertical = if part == 1 {
            let window = light.height * 2 / 3;
            aim(brightest(&light.rows(), window).0, light.height - window)
        } else {
            0.
        };
        Look {
            scaling: Scaling::Actual,
            horizontal: aim(left, light.width - visible),
            vertical,
            part,
            ..toned
        }
    }

    pub fn readable_look(&self, screens: usize) -> Option<Look> {
        let framed = self.framing(screens);
        let step = self.pictures.len().div_ceil(SAMPLED_FRAMES).max(1);
        [Shading::Pattern, Shading::Crisp]
            .map(|shading| Look { shading, ..framed })
            .into_iter()
            .find(|look| {
                let sampled = self.pictures.iter().step_by(step);
                let frames: Vec<Bitmap> = sampled
                    .map(|picture| draw(picture, look, SCREEN_WIDTH * screens, SCREEN_HEIGHT))
                    .collect();
                is_readable(&frames)
            })
    }

    pub fn millis(&self) -> u32 {
        self.pictures.iter().map(|picture| picture.millis).sum()
    }

    pub fn index_at(&self, millis: f32) -> usize {
        let mut elapsed = 0.;
        for (index, picture) in self.pictures.iter().enumerate() {
            elapsed += picture.millis as f32;
            if millis < elapsed {
                return index;
            }
        }
        self.pictures.len().saturating_sub(1)
    }

    pub fn schedule(&self, look: &Look, frame_rate: u8) -> Vec<usize> {
        match self.pictures.len() {
            0 => return Vec::new(),
            1 => return vec![0],
            _ => {}
        }
        let total = self.millis() as f32;
        let (start, end) = (look.start * total, look.end * total);
        let step = 1000. / f32::from(frame_rate.max(1)) * look.speed;
        let count = (((end - start) / step).round() as usize).clamp(1, MAX_FRAMES);
        (0..count)
            .map(|frame| self.index_at(start + frame as f32 * step))
            .collect()
    }
}

const SAMPLED_FRAMES: usize = 16;
const DIMMEST: f32 = 0.025;
const BRIGHTEST: f32 = 0.6;
const ROUGHEST: f32 = 1.7;
const FEWEST_ROWS: usize = 18;
const FEWEST_COLUMNS: usize = 10;
const LEAST_MOTION: f32 = 0.002;
const BLOCK_BORDER: f32 = 0.4;

fn is_readable(frames: &[Bitmap]) -> bool {
    let Some(first) = frames.first() else {
        return false;
    };
    let (width, height) = (first.width, first.height);
    let total = (frames.len() * width * height) as f32;
    let (mut lit, mut borders, mut moved) = (0, 0, 0);
    let (mut rows, mut columns) = (vec![false; height], vec![false; width]);
    for frame in frames {
        for (y, row) in rows.iter_mut().enumerate() {
            for (x, column) in columns.iter_mut().enumerate() {
                let on = frame.is_lit(x, y);
                lit += usize::from(on);
                *row |= on;
                *column |= on;
                moved += usize::from(on != first.is_lit(x, y));
                borders += usize::from(x > 0 && on != frame.is_lit(x - 1, y));
                borders += usize::from(y > 0 && on != frame.is_lit(x, y - 1));
            }
        }
    }
    let used = |lines: &[bool]| lines.iter().filter(|line| **line).count();
    let ends = |lines: &[bool]| {
        let first = lines.iter().position(|line| *line)?;
        Some((first, lines.iter().rposition(|line| *line)?))
    };
    let (Some((top, bottom)), Some((left, right))) = (ends(&rows), ends(&columns)) else {
        return false;
    };
    let edge: Vec<(usize, usize)> = (left..=right)
        .flat_map(|x| [(x, top), (x, bottom)])
        .chain((top..=bottom).flat_map(|y| [(left, y), (right, y)]))
        .collect();
    let on_edge = |frame: &Bitmap| edge.iter().filter(|(x, y)| frame.is_lit(*x, *y)).count();
    let framed: usize = frames.iter().map(on_edge).sum();
    let is_block = framed as f32 > (edge.len() * frames.len()) as f32 * BLOCK_BORDER;
    !is_block
        && (DIMMEST..=BRIGHTEST).contains(&(lit as f32 / total))
        && borders as f32 <= lit as f32 * ROUGHEST
        && moved as f32 >= total * LEAST_MOTION
        && used(&rows) >= FEWEST_ROWS
        && used(&columns) >= FEWEST_COLUMNS
}

const SMALLEST_FRACTION: f32 = 0.5;
const WHOLE_SUBJECT: f32 = 0.98;
const EVEN_SCENE: f32 = 0.1;
const SAME_COPY: f32 = 0.15;
const DISTINCT_HALVES: f32 = 0.5;
const COPY_DRIFT: usize = 32;
const SPECKS: u64 = 500;
const NARROWEST_RANGE: u8 = 32;
const DARKEST_BLACK: u8 = 16;
const LIGHTEST_WHITE: u8 = 239;
const PAPER: u8 = 224;
const PAPER_SHARE: f32 = 0.9;

fn first_common(amounts: &[u64; 256], mut tones: impl Iterator<Item = u8>) -> Option<u8> {
    let specks = amounts.iter().sum::<u64>() / SPECKS;
    let mut seen = 0;
    tones.find(|tone| {
        seen += amounts[usize::from(*tone)];
        seen > specks
    })
}

struct Range {
    low: u8,
    high: u8,
    on_paper: bool,
}

impl Range {
    fn of(clip: &Clip) -> Self {
        let mut amounts = [0_u64; 256];
        let (mut paper, mut border) = (0, 0);
        for picture in &clip.pictures {
            for luma in &picture.luma {
                amounts[usize::from(*luma)] += 1;
            }
            let width = picture.width.max(1);
            for (y, row) in picture.luma.chunks(width).enumerate() {
                let whole_row = y == 0 || y + 1 == picture.height;
                let step = if whole_row { 1 } else { (width - 1).max(1) };
                for luma in row.iter().step_by(step) {
                    border += 1;
                    paper += usize::from(*luma >= PAPER);
                }
            }
        }
        let low = first_common(&amounts, 0..=255).unwrap_or(0);
        let high = first_common(&amounts, (0..=255).rev()).unwrap_or(255);
        Self {
            low,
            high,
            on_paper: border > 0
                && paper as f32 >= border as f32 * PAPER_SHARE
                && high.saturating_sub(low) >= NARROWEST_RANGE,
        }
    }

    fn is_dull(&self) -> bool {
        self.high.saturating_sub(self.low) >= NARROWEST_RANGE
            && (self.low > DARKEST_BLACK || self.high < LIGHTEST_WHITE)
    }

    fn middle(&self) -> u8 {
        if self.is_dull() {
            self.low.midpoint(self.high)
        } else {
            127
        }
    }

    fn is_light(&self, luma: u8) -> bool {
        (luma > self.middle()) != self.on_paper
    }

    fn look(&self) -> Look {
        let look = Look {
            inverted: self.on_paper,
            ..Look::default()
        };
        if !self.is_dull() {
            return look;
        }
        let tone = |luma: u8| {
            let tone = f32::from(luma) / 255.;
            if self.on_paper { 1. - tone } else { tone }
        };
        let distance = (tone(self.low) + tone(self.high)) / 2. - 0.5;
        let gain = (1. / (tone(self.high) - tone(self.low)).abs())
            .min(4.)
            .min(1. / distance.abs().max(f32::EPSILON))
            .max(1.);
        Look {
            contrast: gain.log(4.),
            brightness: (-distance * gain).clamp(-1., 1.),
            ..look
        }
    }
}

struct Light {
    width: usize,
    height: usize,
    amounts: Vec<u64>,
}

impl Light {
    fn of(clip: &Clip, range: &Range) -> Option<Self> {
        let first = clip.pictures.first()?;
        let mut amounts = vec![0; first.width * first.height];
        for picture in &clip.pictures {
            if (picture.width, picture.height) != (first.width, first.height) {
                return None;
            }
            for (amount, luma) in amounts.iter_mut().zip(&picture.luma) {
                if range.is_light(*luma) {
                    *amount += u64::from(picture.millis);
                }
            }
        }
        (!amounts.is_empty()).then_some(Self {
            width: first.width,
            height: first.height,
            amounts,
        })
    }

    fn columns(&self) -> Vec<u64> {
        (0..self.width)
            .map(|x| self.amounts.iter().skip(x).step_by(self.width).sum())
            .collect()
    }

    fn rows(&self) -> Vec<u64> {
        let rows = self.amounts.chunks(self.width);
        rows.map(|row| row.iter().sum()).collect()
    }

    fn difference(&self, distance: usize) -> f32 {
        let pairs = self
            .amounts
            .iter()
            .zip(&self.amounts[distance * self.width..]);
        let (apart, total) = pairs.fold((0, 0), |(apart, total), (above, below)| {
            (apart + above.abs_diff(*below), total + above + below)
        });
        apart as f32 / total.max(1) as f32
    }

    fn copies(&self) -> u8 {
        let repeated = |part: &u8| {
            let longest = self.height / usize::from(*part);
            let shortest = longest - self.height / COPY_DRIFT;
            (shortest.max(2)..=longest).any(|distance| {
                self.difference(distance) < SAME_COPY
                    && self.difference(distance / 2) > DISTINCT_HALVES
            })
        };
        [3, 2].into_iter().find(repeated).unwrap_or(1)
    }
}

fn brightest(amounts: &[u64], window: usize) -> (usize, f32) {
    let total: u64 = amounts.iter().sum();
    let spare = amounts.len() - window;
    let best = (0..=spare)
        .map(|start| (amounts[start..start + window].iter().sum::<u64>(), start))
        .max_by_key(|(sum, start)| (*sum, std::cmp::Reverse((start * 2).abs_diff(spare))));
    best.map_or((0, 1.), |(sum, start)| {
        (
            start,
            if total == 0 {
                1.
            } else {
                sum as f32 / total as f32
            },
        )
    })
}

fn aim(start: usize, spare: usize) -> f32 {
    if spare == 0 {
        0.
    } else {
        1. - 2. * start as f32 / spare as f32
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bitmap {
    pub width: usize,
    pub height: usize,
    lit: Vec<bool>,
}

impl Bitmap {
    pub fn dark(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            lit: vec![false; width * height],
        }
    }

    pub fn set(&mut self, x: usize, y: usize, lit: bool) {
        self.lit[y * self.width + x] = lit;
    }

    pub fn is_lit(&self, x: usize, y: usize) -> bool {
        self.lit[y * self.width + x]
    }

    pub fn pages(&self) -> Vec<u8> {
        let mut bytes = vec![0; self.width * self.height.div_ceil(8)];
        for (index, _) in self.lit.iter().enumerate().filter(|(_, lit)| **lit) {
            let (x, y) = (index % self.width, index / self.width);
            bytes[y / 8 * self.width + x] |= 1 << (y % 8);
        }
        bytes
    }

    pub fn lit_count(&self) -> usize {
        self.lit.iter().filter(|lit| **lit).count()
    }

    pub fn crop(&self, left: usize, width: usize) -> Self {
        let lit = (0..self.height)
            .flat_map(|y| (left..left + width).map(move |x| (x, y)))
            .map(|(x, y)| self.is_lit(x, y))
            .collect();
        Self {
            width,
            height: self.height,
            lit,
        }
    }

    fn placed(self, top: usize) -> Self {
        let mut lit = vec![false; top * self.width];
        lit.extend(self.lit);
        lit.resize(SCREEN_HEIGHT * self.width, false);
        Self {
            width: self.width,
            height: SCREEN_HEIGHT,
            lit,
        }
    }

    pub fn runs(&self) -> impl Iterator<Item = (usize, usize, usize)> + '_ {
        (0..self.height).flat_map(move |y| {
            let mut x = 0;
            std::iter::from_fn(move || {
                while x < self.width && !self.is_lit(x, y) {
                    x += 1;
                }
                let start = x;
                while x < self.width && self.is_lit(x, y) {
                    x += 1;
                }
                (x > start).then_some((start, y, x - start))
            })
        })
    }
}

fn turned(
    picture: &Picture,
    turns: u8,
    part: u8,
) -> (usize, usize, impl Fn(usize, usize) -> f32 + '_) {
    let (width, height) = (picture.width, (picture.height / usize::from(part)).max(1));
    let (turned_width, turned_height) = if turns % 2 == 0 {
        (width, height)
    } else {
        (height, width)
    };
    let sample = move |x: usize, y: usize| {
        let (x, y) = match turns % 4 {
            0 => (x, y),
            1 => (y, height - 1 - x),
            2 => (width - 1 - x, height - 1 - y),
            _ => (width - 1 - y, x),
        };
        f32::from(picture.luma[y * width + x]) / 255.
    };
    (turned_width, turned_height, sample)
}

fn covered(pixel: usize, offset: f32, scale: f32, limit: usize) -> Option<(usize, usize)> {
    let from = (pixel as f32 - offset) / scale;
    let to = (pixel as f32 + 1. - offset) / scale;
    let middle = (from + to) / 2.;
    if middle < 0. || middle >= limit as f32 {
        return None;
    }
    let first = (from.round().max(0.) as usize).min(limit - 1);
    let last = (to.round().max(0.) as usize).min(limit);
    if last > first {
        Some((first, last))
    } else {
        Some((middle as usize, middle as usize + 1))
    }
}

fn tones(picture: &Picture, look: &Look, width: usize, height: usize) -> Vec<f32> {
    let (source_width, source_height, sample) = turned(picture, look.quarter_turns, look.part);
    if source_width == 0 || source_height == 0 {
        return vec![0.; width * height];
    }
    let (across, down) = (
        width as f32 / source_width as f32,
        height as f32 / source_height as f32,
    );
    let base = match look.scaling {
        Scaling::Fill => across.max(down),
        Scaling::Fit => across.min(down),
        Scaling::Actual => SCREEN_HEIGHT as f32 / picture.height as f32,
    };
    let scale = base * look.zoom;
    let left = (width as f32 - source_width as f32 * scale) / 2. * (1. - look.horizontal);
    let top = (height as f32 - source_height as f32 * scale) / 2. * (1. - look.vertical);
    let gain = 4f32.powf(look.contrast);
    let mut tones = Vec::with_capacity(width * height);
    for y in 0..height {
        let rows = covered(y, top, scale, source_height);
        for x in 0..width {
            let columns = covered(x, left, scale, source_width);
            let (Some((top, bottom)), Some((left, right))) = (rows, columns) else {
                tones.push(0.);
                continue;
            };
            let mut sum = 0.;
            for source_y in top..bottom {
                for source_x in left..right {
                    sum += sample(source_x, source_y);
                }
            }
            let tone = sum / ((bottom - top) * (right - left)) as f32;
            let tone = if look.inverted { 1. - tone } else { tone };
            tones.push(((tone - 0.5) * gain + 0.5 + look.brightness).clamp(0., 1.));
        }
    }
    tones
}

fn diffuse(mut tones: Vec<f32>, width: usize, height: usize) -> Vec<bool> {
    let mut lit = Vec::with_capacity(tones.len());
    for y in 0..height {
        for x in 0..width {
            let index = y * width + x;
            let on = tones[index] > 0.5;
            let error = tones[index] - if on { 1. } else { 0. };
            lit.push(on);
            if x + 1 < width {
                tones[index + 1] += error * 7. / 16.;
            }
            if y + 1 < height {
                if x > 0 {
                    tones[index + width - 1] += error * 3. / 16.;
                }
                tones[index + width] += error * 5. / 16.;
                if x + 1 < width {
                    tones[index + width + 1] += error / 16.;
                }
            }
        }
    }
    lit
}

pub fn draw(picture: &Picture, look: &Look, width: usize, height: usize) -> Bitmap {
    let tones = tones(picture, look, width, height);
    let two_tone = picture
        .luma
        .iter()
        .all(|luma| matches!(luma, 0..=8 | 247..));
    let lit = match look.shading {
        Shading::Crisp => tones.into_iter().map(|tone| tone > 0.5).collect(),
        Shading::Pattern if two_tone => tones.into_iter().map(|tone| tone >= 0.5).collect(),
        Shading::Smooth => diffuse(tones, width, height),
        Shading::Pattern => tones
            .into_iter()
            .enumerate()
            .map(|(index, tone)| {
                let level = BAYER[index / width % 8][index % width % 8];
                tone > (f32::from(level) + 0.5) / 64.
            })
            .collect(),
    };
    Bitmap { width, height, lit }
}

fn animate(clip: &Clip, look: &Look, frame_rate: u8, width: usize, area: Area) -> Vec<Bitmap> {
    let mut frames: Vec<Bitmap> = Vec::new();
    let mut previous = None;
    for index in clip.schedule(look, frame_rate) {
        let frame = match frames.last() {
            Some(last) if previous == Some(index) => last.clone(),
            _ => draw(&clip.pictures[index], look, width, area.height).placed(area.top),
        };
        previous = Some(index);
        frames.push(frame);
    }
    frames
}

pub fn compose(project: &Project, clips: [Option<&Clip>; 2]) -> [Vec<Bitmap>; 2] {
    let render = |side: Side, source: Side, width: usize| {
        clips[source.index()].map_or_else(Vec::new, |clip| {
            let look = &project.panels[source.index()].look;
            animate(clip, look, project.frame_rate, width, project.area(side))
        })
    };
    match project.arrangement {
        Arrangement::Separate => Side::ALL.map(|side| render(side, side, SCREEN_WIDTH)),
        Arrangement::Mirror => Side::ALL.map(|side| render(side, Side::Left, SCREEN_WIDTH)),
        Arrangement::Span => {
            let frames = render(Side::Left, Side::Left, SCREEN_WIDTH * 2);
            Side::ALL.map(|side| {
                frames
                    .iter()
                    .map(|frame| frame.crop(side.index() * SCREEN_WIDTH, SCREEN_WIDTH))
                    .collect()
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(width: usize, height: usize, tone: impl Fn(usize, usize) -> u8) -> Picture {
        let luma = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .map(|(x, y)| tone(x, y))
            .collect();
        Picture {
            width,
            height,
            luma,
            millis: 100,
        }
    }

    fn flat(tone: u8) -> Picture {
        picture(32, 128, |_, _| tone)
    }

    fn crisp() -> Look {
        Look {
            shading: Shading::Crisp,
            ..Look::default()
        }
    }

    #[test]
    fn only_clear_moving_pictures_are_readable() {
        let clip = |tone: fn(usize, usize, usize) -> bool| Clip {
            pictures: (0..4)
                .map(|frame| Picture {
                    width: 64,
                    height: 64,
                    luma: (0..64 * 64)
                        .map(|pixel| {
                            if tone(pixel % 64, pixel / 64, frame) {
                                255
                            } else {
                                0
                            }
                        })
                        .collect(),
                    millis: 100,
                })
                .collect(),
        };
        let readable = |clip: Clip| clip.readable_look(1).is_some();
        assert!(!readable(clip(|_, _, _| false)));
        assert!(!readable(clip(|x, y, _| x + y == 40)));
        let moving = clip(|x, y, frame| {
            let across = x.abs_diff(28 + frame * 3);
            across + y.abs_diff(32) < 26
        });
        assert!(readable(moving.clone()));
        let hole = clip(|x, y, frame| {
            (4..60).contains(&y)
                && !((20 + frame * 3..32 + frame * 3).contains(&x) && (20..44).contains(&y))
        });
        assert!(!readable(hole));
        let still = Clip {
            pictures: vec![moving.pictures[0].clone(); 4],
        };
        assert!(!readable(still));
        let noise = clip(|x, y, frame| (x * 7 + y * 13 + frame) % 5 < 2);
        assert!(!readable(noise));
    }

    #[test]
    fn black_stays_dark_and_white_stays_lit_in_every_shading() {
        for shading in Shading::ALL {
            let look = Look {
                shading,
                ..Look::default()
            };
            assert_eq!(draw(&flat(0), &look, 32, 128).lit_count(), 0);
            assert_eq!(draw(&flat(255), &look, 32, 128).lit_count(), 4096);
        }
    }

    #[test]
    fn dithering_lights_pixels_in_proportion_to_the_tone() {
        for shading in [Shading::Pattern, Shading::Smooth] {
            let look = Look {
                shading,
                ..Look::default()
            };
            let lit = draw(&flat(64), &look, 32, 128).lit_count();
            assert!((950..=1100).contains(&lit), "{shading:?} lit {lit}");
        }
    }

    #[test]
    fn fill_crops_and_fit_adds_dark_bars() {
        let white = picture(100, 100, |_, _| 255);
        assert_eq!(draw(&white, &crisp(), 32, 128).lit_count(), 4096);
        let fit = Look {
            scaling: Scaling::Fit,
            ..crisp()
        };
        let frame = draw(&white, &fit, 32, 128);
        assert_eq!(frame.lit_count(), 32 * 32);
        assert!(!frame.is_lit(0, 47) && frame.is_lit(0, 48));
        assert!(frame.is_lit(0, 79) && !frame.is_lit(0, 80));
    }

    #[test]
    fn position_moves_the_visible_part_of_a_cropped_picture() {
        let half = picture(256, 128, |x, _| if x < 128 { 0 } else { 255 });
        let at = |horizontal| {
            let look = Look {
                horizontal,
                ..crisp()
            };
            draw(&half, &look, 32, 128).lit_count()
        };
        assert_eq!(at(1.), 0);
        assert_eq!(at(0.), 2048);
        assert_eq!(at(-1.), 4096);
    }

    #[test]
    fn turning_is_clockwise() {
        let top = picture(128, 128, |_, y| if y < 64 { 255 } else { 0 });
        let lit_corner = |quarter_turns| {
            let look = Look {
                quarter_turns,
                ..crisp()
            };
            let frame = draw(&top, &look, 128, 128);
            [(64, 5), (122, 64), (64, 122), (5, 64)].map(|(x, y)| frame.is_lit(x, y))
        };
        assert!(lit_corner(0)[0] && !lit_corner(0)[2]);
        assert!(lit_corner(1)[1] && !lit_corner(1)[3]);
        assert!(lit_corner(2)[2] && !lit_corner(2)[0]);
        assert!(lit_corner(3)[3] && !lit_corner(3)[1]);
    }

    #[test]
    fn inverting_and_brightness_change_the_picture() {
        let inverted = Look {
            inverted: true,
            ..crisp()
        };
        assert_eq!(draw(&flat(0), &inverted, 32, 128).lit_count(), 4096);
        let brighter = Look {
            brightness: 0.5,
            ..crisp()
        };
        assert_eq!(draw(&flat(40), &brighter, 32, 128).lit_count(), 4096);
    }

    fn clip(count: u8) -> Clip {
        Clip {
            pictures: (0..count).map(|index| flat(index * 25)).collect(),
        }
    }

    #[test]
    fn schedule_follows_rate_speed_and_trim() {
        let look = Look::default();
        assert_eq!(clip(10).schedule(&look, 10), [0, 1, 2, 3, 4, 5, 6, 7, 8, 9]);
        assert_eq!(clip(10).schedule(&look, 20).len(), 20);
        let fast = Look { speed: 2., ..look };
        assert_eq!(clip(10).schedule(&fast, 10), [0, 2, 4, 6, 8]);
        let trimmed = Look {
            start: 0.5,
            end: 0.8,
            ..look
        };
        assert_eq!(clip(10).schedule(&trimmed, 10), [5, 6, 7]);
        assert_eq!(clip(1).schedule(&look, 15), [0]);
        assert!(clip(0).schedule(&look, 15).is_empty());
    }

    #[test]
    fn schedule_never_exceeds_the_frame_limit() {
        let slow = Look {
            speed: 0.25,
            ..Look::default()
        };
        let mut long = clip(10);
        long.pictures[9].millis = 60_000;
        assert_eq!(long.schedule(&slow, 20).len(), MAX_FRAMES);
    }

    #[test]
    fn spanning_splits_one_picture_between_the_screens() {
        let half = Clip {
            pictures: vec![picture(64, 128, |x, _| if x < 32 { 255 } else { 0 })],
        };
        let mut project = Project {
            arrangement: Arrangement::Span,
            ..Project::default()
        };
        project.panels[0].look = crisp();
        let [left, right] = compose(&project, [Some(&half), None]);
        assert_eq!((left[0].width, left[0].lit_count()), (32, 4096));
        assert_eq!((right[0].width, right[0].lit_count()), (32, 0));

        project.arrangement = Arrangement::Separate;
        assert!(compose(&project, [Some(&half), None])[1].is_empty());
        project.arrangement = Arrangement::Mirror;
        let [left, right] = compose(&project, [Some(&half), None]);
        assert_eq!(left, right);
    }

    #[test]
    fn the_picture_stays_inside_its_area_on_each_screen() {
        let white = Clip {
            pictures: vec![flat(255)],
        };
        let mut project = Project {
            arrangement: Arrangement::Mirror,
            ..Project::default()
        };
        project.panels[0].room = Room::Free;
        project.panels[0]
            .caption
            .toggle(crate::domain::caption::Item::Layer);
        project.panels[1].room = Room::Custom;
        project.panels[1].custom = Area {
            top: 40,
            height: 20,
        };
        let rows = |frames: &Vec<Bitmap>| -> Vec<usize> {
            assert_eq!(frames[0].height, SCREEN_HEIGHT);
            (0..SCREEN_HEIGHT)
                .filter(|&y| (0..SCREEN_WIDTH).all(|x| frames[0].is_lit(x, y)))
                .collect()
        };
        let frames = compose(&project, [Some(&white), None]);
        assert_eq!(rows(&frames[0]), (12..128).collect::<Vec<_>>());
        assert_eq!(rows(&frames[1]), (40..60).collect::<Vec<_>>());
        project.arrangement = Arrangement::Span;
        let frames = compose(&project, [Some(&white), None]);
        assert_eq!(rows(&frames[0]), (40..60).collect::<Vec<_>>());
        let wild = Area {
            top: 900,
            height: 0,
        };
        assert_eq!(
            wild.sanitized(),
            Area {
                top: 112,
                height: 16
            }
        );
    }

    #[test]
    fn one_part_of_a_repeated_picture_can_be_shown() {
        let stacked = picture(32, 96, |_, y| if y % 32 < 16 { 255 } else { 0 });
        let look = Look { part: 3, ..crisp() };
        let shown = draw(&stacked, &look, 32, 32);
        assert!((0..32).all(|y| shown.is_lit(5, y) == (y < 16)));
    }

    #[test]
    fn projects_with_fewer_layer_names_still_open() {
        let saved = r#"{"layer_names": ["Base", "", "", ""], "started": true}"#;
        let project: Project = serde_json::from_str(saved).unwrap();
        let mut project = project.sanitized();
        assert_eq!(project.layer_text(0), *b"Base ");
        assert_eq!(project.layer_text(15), *b"     ");
        project.number_layers();
        assert_eq!(project.layer_text(15), *b"L15  ");
        project.clear_layer_names();
        assert!(!project.has_layer_names());
    }

    fn clip_of(pictures: Vec<Picture>) -> Clip {
        Clip { pictures }
    }

    #[test]
    fn framing_keeps_every_pixel_of_the_subject_of_a_wide_picture() {
        let subject = |x: usize, y: usize| (20..44).contains(&x) && (80..110).contains(&y);
        let clip = clip_of(vec![picture(64, 128, |x, y| {
            if subject(x, y) && (x + y) % 2 == 0 {
                255
            } else {
                0
            }
        })]);
        let look = clip.framing(1);
        assert_eq!((look.scaling, look.part), (Scaling::Actual, 1));
        assert_eq!(clip.preview(0, &look, 1).unwrap().lit_count(), 24 * 30 / 2);
        let beside_text = draw(&clip.pictures[0], &look, 32, 85);
        assert_eq!(beside_text.lit_count(), 24 * 30 / 2);
        assert_eq!(clip.framing(2), Look::default());
    }

    #[test]
    fn framing_shows_one_of_the_repeated_copies() {
        let copies = |distance: usize, step: usize| {
            picture(32, 128, move |x, y| {
                let (copy, row) = (y / distance, y % distance);
                let left = (step + copy) % 2 * 8;
                let inside = (left..left + 16).contains(&x) && (4..16).contains(&row);
                if inside && (copy + 1) * distance <= 128 {
                    255
                } else {
                    0
                }
            })
        };
        for (distance, part) in [(40, 3), (42, 3), (64, 2), (128, 1)] {
            let clip = clip_of(vec![copies(distance, 0), copies(distance, 1)]);
            let look = clip.framing(1);
            assert_eq!(look.part, part, "copies {distance} apart");
            assert_eq!(clip.preview(0, &look, 1).unwrap().lit_count(), 16 * 12);
        }
    }

    #[test]
    fn framing_shows_all_of_a_picture_too_wide_to_crop() {
        let clip = clip_of(vec![picture(256, 128, |_, _| 255)]);
        assert_eq!(clip.framing(1).scaling, Scaling::Fit);
        let subject = |x: usize, y: usize| (8..52).contains(&x) && (80..110).contains(&y);
        let broad = picture(64, 128, |x, y| if subject(x, y) { 255 } else { 0 });
        let clip = clip_of(vec![broad]);
        assert_eq!(clip.framing(1).scaling, Scaling::Fit);
        let shown = clip.preview(0, &clip.framing(1), 1).unwrap();
        assert_eq!(shown.lit_count(), 22 * 15);
        assert_eq!(clip_of(vec![flat(0)]).framing(1).scaling, Scaling::Actual);
        assert_eq!(Clip::default().framing(1), Look::default());
    }

    #[test]
    fn shrinking_a_two_tone_picture_leaves_no_dotted_lines() {
        let line = picture(64, 128, |_, y| if y == 64 { 255 } else { 0 });
        let fit = Look {
            scaling: Scaling::Fit,
            ..Look::default()
        };
        assert_eq!(draw(&line, &fit, 32, 128).lit_count(), 32);
    }

    #[test]
    fn a_dull_picture_uses_the_whole_range() {
        let dull = clip_of(vec![picture(32, 128, |x, _| if x < 16 { 64 } else { 128 })]);
        let look = dull.framing(1);
        assert!(!look.inverted);
        let shown = draw(&dull.pictures[0], &look, 32, 128);
        assert!((0..128).all(|y| !shown.is_lit(3, y) && shown.is_lit(28, y)));
    }

    #[test]
    fn a_nearly_white_picture_keeps_its_drawing() {
        let pale = clip_of(vec![picture(
            32,
            128,
            |x, _| if x < 16 { 214 } else { 255 },
        )]);
        let shown = draw(&pale.pictures[0], &pale.framing(1), 32, 128);
        let lit = |columns: std::ops::Range<usize>| {
            columns
                .flat_map(|x| (0..128).map(move |y| (x, y)))
                .filter(|&(x, y)| shown.is_lit(x, y))
                .count()
        };
        assert!(lit(0..16).abs_diff(lit(16..32)) > 500);
    }

    #[test]
    fn a_drawing_on_white_paper_becomes_light_on_dark() {
        let subject = |x: usize, y: usize| (12..20).contains(&x) && (50..70).contains(&y);
        let paper = clip_of(vec![picture(
            32,
            128,
            |x, y| {
                if subject(x, y) { 0 } else { 255 }
            },
        )]);
        let look = paper.framing(1);
        assert!(look.inverted);
        assert_eq!(draw(&paper.pictures[0], &look, 32, 128).lit_count(), 8 * 20);
        assert!(paper.framing(2).inverted);
    }

    #[test]
    fn plain_and_two_tone_pictures_keep_the_default_look() {
        let stars = picture(32, 128, |x, y| if (x, y) == (5, 60) { 255 } else { 0 });
        for clip in [flat(0), flat(255), flat(90), stars] {
            assert_eq!(clip_of(vec![clip]).framing(2), Look::default());
        }
    }

    #[test]
    fn the_time_to_turn_off_walks_through_the_choices() {
        let mut project = Project::default();
        assert_eq!(project.sleep_seconds, 300);
        project.change_sleep(false);
        assert_eq!(project.sleep_seconds, 120);
        for _ in 0..20 {
            project.change_sleep(true);
        }
        assert_eq!(project.sleep_seconds, 0);
        for _ in 0..20 {
            project.change_sleep(false);
        }
        assert_eq!(project.sleep_seconds, 15);
        project.sleep_seconds = 7;
        assert_eq!(project.sanitized().sleep_seconds, 300);
        let old: Project = serde_json::from_str("{}").unwrap();
        assert_eq!(old.sanitized().sleep_seconds, 300);
    }

    #[test]
    fn runs_cover_exactly_the_lit_pixels() {
        let frame = draw(&flat(90), &Look::default(), 32, 128);
        let mut covered = 0;
        for (x, y, length) in frame.runs() {
            assert!((x..x + length).all(|x| frame.is_lit(x, y)));
            covered += length;
        }
        assert_eq!(covered, frame.lit_count());
    }

    #[test]
    fn damaged_settings_are_brought_back_into_range() {
        let project = Project {
            frame_rate: 0,
            panels: [
                Panel {
                    look: Look {
                        zoom: f32::NAN,
                        speed: 0.,
                        start: 0.9,
                        end: 0.1,
                        ..Look::default()
                    },
                    ..Panel::default()
                },
                Panel::default(),
            ],
            ..Project::default()
        }
        .sanitized();
        let look = project.panels[0].look;
        assert_eq!(project.frame_rate, 15);
        assert_eq!((look.zoom, look.speed), (1., 0.25));
        assert_eq!((look.start, look.end), (0.9, 0.9));
    }
}
