use serde_json::Value;
use thiserror::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Control {
    Key { row: u8, col: u8 },
    Encoder { index: u8, clockwise: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Left,
    Right,
    Up,
    Down,
}

const SMALLEST_MOVE: f32 = 0.3;
const SIDEWAYS_COST: f32 = 2.;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub control: Control,
    pub center_x: f32,
    pub center_y: f32,
    pub width: f32,
    pub height: f32,
    pub rotation: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Definition {
    pub name: String,
    pub rows: u8,
    pub cols: u8,
    pub placements: Vec<Placement>,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Error, PartialEq)]
pub enum LayoutError {
    #[error("the keyboard definition has no {0}")]
    Missing(&'static str),
    #[error("the keyboard definition has an invalid key label: {0}")]
    Label(String),
}

impl Definition {
    pub fn encoder_count(&self) -> u8 {
        self.placements
            .iter()
            .filter_map(|placement| match placement.control {
                Control::Encoder { index, .. } => Some(index.saturating_add(1)),
                Control::Key { .. } => None,
            })
            .max()
            .unwrap_or(0)
    }

    pub fn neighbor(&self, from: Control, direction: Direction) -> Option<Control> {
        let start = self
            .placements
            .iter()
            .find(|placement| placement.control == from)?;
        let distance = |placement: &Placement| {
            let (x, y) = (
                placement.center_x - start.center_x,
                placement.center_y - start.center_y,
            );
            let (ahead, sideways) = match direction {
                Direction::Left => (-x, y),
                Direction::Right => (x, y),
                Direction::Up => (-y, x),
                Direction::Down => (y, x),
            };
            (ahead > SMALLEST_MOVE).then_some(ahead + sideways.abs() * SIDEWAYS_COST)
        };
        self.placements
            .iter()
            .filter_map(|placement| Some((distance(placement)?, placement.control)))
            .min_by(|(near, _), (far, _)| near.total_cmp(far))
            .map(|(_, control)| control)
    }

    pub fn parse(json: &Value) -> Result<Self, LayoutError> {
        let dimension = |field: &'static str| {
            json["matrix"][field]
                .as_u64()
                .and_then(|value| u8::try_from(value).ok())
                .ok_or(LayoutError::Missing(field))
        };
        let rows = dimension("rows")?;
        let cols = dimension("cols")?;
        let keymap = json["layouts"]["keymap"]
            .as_array()
            .ok_or(LayoutError::Missing("layout"))?;
        let mut placements = place(keymap)?;
        if placements.is_empty() {
            return Err(LayoutError::Missing("keys"));
        }
        if let Some(outside) = placements.iter().find(
            |placement| matches!(placement.control, Control::Key { row, col } if row >= rows || col >= cols),
        ) {
            return Err(LayoutError::Label(format!("{:?}", outside.control)));
        }
        let (width, height) = normalize(&mut placements);
        Ok(Self {
            name: json["name"].as_str().unwrap_or("Keyboard").to_string(),
            rows,
            cols,
            placements,
            width,
            height,
        })
    }
}

fn place(keymap: &[Value]) -> Result<Vec<Placement>, LayoutError> {
    let mut placements = Vec::new();
    let (mut rotation, mut origin_x, mut origin_y) = (0.0_f32, 0.0_f32, 0.0_f32);
    let (mut x, mut y) = (0.0_f32, 0.0_f32);
    for row in keymap.iter().filter_map(Value::as_array) {
        let (mut width, mut height, mut decoration) = (1.0_f32, 1.0_f32, false);
        for item in row {
            if let Some(label) = item.as_str() {
                if !decoration {
                    let (center_x, center_y) = rotate(
                        (x + width / 2.0, y + height / 2.0),
                        (origin_x, origin_y),
                        rotation,
                    );
                    placements.push(Placement {
                        control: parse_label(label)?,
                        center_x,
                        center_y,
                        width,
                        height,
                        rotation,
                    });
                }
                x += width;
                (width, height, decoration) = (1.0, 1.0, false);
                continue;
            }
            let number = |field: &str| item[field].as_f64().map(|value| value as f32);
            if let Some(value) = number("r") {
                rotation = value;
            }
            if let Some(value) = number("rx") {
                origin_x = value;
                (x, y) = (origin_x, origin_y);
            }
            if let Some(value) = number("ry") {
                origin_y = value;
                (x, y) = (origin_x, origin_y);
            }
            x += number("x").unwrap_or(0.0);
            y += number("y").unwrap_or(0.0);
            width = number("w").unwrap_or(width);
            height = number("h").unwrap_or(height);
            decoration = item["d"].as_bool().unwrap_or(decoration);
        }
        x = origin_x;
        y += 1.0;
    }
    Ok(placements)
}

fn rotate(point: (f32, f32), origin: (f32, f32), degrees: f32) -> (f32, f32) {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (dx, dy) = (point.0 - origin.0, point.1 - origin.1);
    (
        origin.0 + dx * cos - dy * sin,
        origin.1 + dx * sin + dy * cos,
    )
}

fn parse_label(label: &str) -> Result<Control, LayoutError> {
    let invalid = || LayoutError::Label(label.to_string());
    let mut legends = label.split('\n');
    let (first, second) = legends
        .next()
        .and_then(|pair| pair.split_once(','))
        .ok_or_else(invalid)?;
    let first = first.trim().parse::<u8>().map_err(|_| invalid())?;
    let second = second.trim().parse::<u8>().map_err(|_| invalid())?;
    if legends.any(|legend| legend == "e") {
        return Ok(Control::Encoder {
            index: first,
            clockwise: second == 1,
        });
    }
    Ok(Control::Key {
        row: first,
        col: second,
    })
}

fn normalize(placements: &mut [Placement]) -> (f32, f32) {
    let extent = |placement: &Placement| {
        let (sin, cos) = placement.rotation.to_radians().sin_cos();
        (
            (placement.width * cos.abs() + placement.height * sin.abs()) / 2.0,
            (placement.width * sin.abs() + placement.height * cos.abs()) / 2.0,
        )
    };
    let (mut left, mut top) = (f32::MAX, f32::MAX);
    let (mut right, mut bottom) = (f32::MIN, f32::MIN);
    for placement in placements.iter() {
        let (half_width, half_height) = extent(placement);
        left = left.min(placement.center_x - half_width);
        right = right.max(placement.center_x + half_width);
        top = top.min(placement.center_y - half_height);
        bottom = bottom.max(placement.center_y + half_height);
    }
    for placement in placements.iter_mut() {
        placement.center_x -= left;
        placement.center_y -= top;
    }
    (right - left, bottom - top)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn places_keys_and_encoders_from_kle_rows() {
        let definition = Definition::parse(&json!({
            "name": "Mini",
            "matrix": {"rows": 1, "cols": 2},
            "layouts": {"keymap": [
                ["0,0", {"x": 1, "w": 2}, "0,1"],
                [{"y": 0.5}, "0,1\n\n\n\n\n\n\n\n\ne", {"d": true}, ""]
            ]}
        }))
        .unwrap();

        assert_eq!(definition.placements.len(), 3);
        let wide = definition.placements[1];
        assert_eq!(wide.control, Control::Key { row: 0, col: 1 });
        assert_eq!((wide.center_x, wide.center_y, wide.width), (3.0, 0.5, 2.0));
        let encoder = definition.placements[2];
        assert_eq!(
            encoder.control,
            Control::Encoder {
                index: 0,
                clockwise: true
            }
        );
        assert_eq!((encoder.center_x, encoder.center_y), (0.5, 2.0));
        assert_eq!(definition.encoder_count(), 1);
        assert_eq!((definition.width, definition.height), (4.0, 2.5));
    }

    #[test]
    fn arrows_reach_the_nearest_key_in_their_direction() {
        let definition = Definition::parse(&json!({
            "matrix": {"rows": 2, "cols": 3},
            "layouts": {"keymap": [["0,0", "0,1", {"x": 4}, "0,2"], ["1,0", "1,1", {"x": 4}, "1,2"]]}
        }))
        .unwrap();
        let key = |row, col| Control::Key { row, col };
        let next = |from, direction| definition.neighbor(from, direction);
        assert_eq!(next(key(0, 0), Direction::Right), Some(key(0, 1)));
        assert_eq!(next(key(0, 1), Direction::Right), Some(key(0, 2)));
        assert_eq!(next(key(0, 2), Direction::Down), Some(key(1, 2)));
        assert_eq!(next(key(1, 2), Direction::Left), Some(key(1, 1)));
        assert_eq!(next(key(1, 1), Direction::Up), Some(key(0, 1)));
        assert_eq!(next(key(0, 0), Direction::Left), None);
        assert_eq!(next(key(9, 9), Direction::Left), None);
    }

    #[test]
    fn rotates_around_the_given_origin() {
        let definition = Definition::parse(&json!({
            "matrix": {"rows": 1, "cols": 2},
            "layouts": {"keymap": [["0,0"], [{"r": 90, "rx": 5, "ry": 5}, "0,1"]]}
        }))
        .unwrap();
        let rotated = definition.placements[1];
        assert!((rotated.center_x - 4.5).abs() < 1e-4);
        assert!((rotated.center_y - 5.5).abs() < 1e-4);
    }

    #[test]
    fn rejects_keys_outside_the_matrix_and_broken_labels() {
        let with_key = |label: &str| {
            Definition::parse(&json!({
                "matrix": {"rows": 1, "cols": 1},
                "layouts": {"keymap": [[label]]}
            }))
        };
        assert!(matches!(with_key("1,0"), Err(LayoutError::Label(_))));
        assert!(matches!(with_key("hello"), Err(LayoutError::Label(_))));
        assert_eq!(
            Definition::parse(&json!({})),
            Err(LayoutError::Missing("rows"))
        );
    }
}
