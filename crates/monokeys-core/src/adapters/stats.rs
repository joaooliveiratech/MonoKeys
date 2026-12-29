use super::backup::{read_json, write_json};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, os::unix::fs::PermissionsExt, path::PathBuf};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TypingStats {
    pub total_presses: u64,
    pub peak_wpm: u16,
    pub key_counts: BTreeMap<String, u64>,
    pub layer_counts: BTreeMap<u8, u64>,
}

impl TypingStats {
    pub fn record(&mut self, row: u8, col: u8, layer: u8) {
        self.total_presses = self.total_presses.saturating_add(1);
        *self.key_counts.entry(format!("{row},{col}")).or_insert(0) += 1;
        *self.layer_counts.entry(layer).or_insert(0) += 1;
    }

    pub fn count(&self, row: u8, col: u8) -> u64 {
        self.key_counts
            .get(&format!("{row},{col}"))
            .copied()
            .unwrap_or(0)
    }

    pub fn max_key_count(&self) -> u64 {
        self.key_counts.values().copied().max().unwrap_or(0)
    }

    pub fn heat(&self, row: u8, col: u8) -> f32 {
        let max = self.max_key_count();
        if max == 0 {
            return 0.0;
        }
        (self.count(row, col) as f32 / max as f32).clamp(0.0, 1.0)
    }

    pub fn reset(&mut self) {
        self.total_presses = 0;
        self.peak_wpm = 0;
        self.key_counts.clear();
        self.layer_counts.clear();
    }
}

#[derive(Clone)]
pub struct StatsStore {
    path: PathBuf,
}

impl StatsStore {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn default_path() -> PathBuf {
        dirs::data_dir()
            .unwrap_or_else(std::env::temp_dir)
            .join("MonoKeys")
            .join("stats.json")
    }

    pub fn load(&self) -> TypingStats {
        read_json(&self.path).unwrap_or_default()
    }

    pub fn save(&self, stats: &TypingStats) {
        if let Some(parent) = self.path.parent() {
            let _ = fs::create_dir_all(parent);
            let _ = fs::set_permissions(parent, fs::Permissions::from_mode(0o700));
        }
        let _ = write_json(&self.path, stats);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_and_normalizes_key_heatmap() {
        let mut stats = TypingStats::default();
        stats.record(1, 2, 0);
        stats.record(1, 2, 0);
        stats.record(0, 0, 1);
        assert_eq!(stats.total_presses, 3);
        assert_eq!(stats.count(1, 2), 2);
        assert_eq!(stats.heat(1, 2), 1.0);
        assert!((stats.heat(0, 0) - 0.5).abs() < 0.01);
        assert_eq!(stats.layer_counts.get(&1), Some(&1));
        stats.reset();
        assert_eq!(stats.total_presses, 0);
        assert_eq!(stats.heat(1, 2), 0.0);
    }
}
