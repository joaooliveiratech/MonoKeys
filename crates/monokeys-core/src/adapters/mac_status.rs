use crate::domain::caption::HostStatus;
use std::process::Command;

fn percentage(report: &str) -> Option<u8> {
    let (before, _) = report.split_once('%')?;
    let digits = before
        .rsplit(|letter: char| !letter.is_ascii_digit())
        .next()?;
    digits.parse().ok().filter(|percent| *percent <= 100)
}

fn read_volume() -> Option<u8> {
    let output = Command::new("/usr/bin/osascript")
        .args(["-e", "output volume of (get volume settings)"])
        .output()
        .ok()?;
    String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse::<u8>()
        .ok()
        .map(|v| v.min(100))
}

fn read_now_playing() -> Option<String> {
    let script = r#"
if application "Spotify" is running then
    tell application "Spotify"
        if player state is playing then return name of current track
    end tell
end if
if application "Music" is running then
    tell application "Music"
        if player state is playing then return name of current track
    end tell
end if
return ""
"#;
    let output = Command::new("/usr/bin/osascript")
        .args(["-e", script])
        .output()
        .ok()?;
    let track = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if track.is_empty() {
        None
    } else {
        Some(track.chars().take(5).collect())
    }
}

fn read_mic_active() -> bool {
    let output = Command::new("/bin/ps").args(["-axo", "comm"]).output().ok();
    let Some(output) = output else {
        return false;
    };
    let text = String::from_utf8_lossy(&output.stdout).to_lowercase();
    ["zoom.us", "microsoft teams", "facetime", "discord", "webex"]
        .iter()
        .any(|app| text.contains(app))
}

fn read_cpu_percent() -> Option<u8> {
    let output = Command::new("/bin/ps")
        .args(["-A", "-o", "%cpu"])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    let total: f32 = text
        .lines()
        .skip(1)
        .filter_map(|line| line.trim().parse::<f32>().ok())
        .sum();
    let cores = std::thread::available_parallelism()
        .map(|n| n.get() as f32)
        .unwrap_or(1.0);
    Some(((total / cores).round() as u32).min(100) as u8)
}

pub fn read() -> HostStatus {
    let battery = Command::new("/usr/bin/pmset")
        .args(["-g", "batt"])
        .output()
        .ok()
        .and_then(|output| percentage(&String::from_utf8_lossy(&output.stdout)));
    HostStatus {
        battery,
        clock: chrono::Local::now().format("%H:%M").to_string(),
        now_playing: read_now_playing(),
        mic_active: read_mic_active(),
        pomodoro: None,
        volume: read_volume(),
        cpu_percent: read_cpu_percent(),
        status: Some("MAC  ".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_battery_report() {
        let report = "Now drawing from 'Battery Power'\n -InternalBattery-0 (id=123)\t87%; discharging; 5:10 remaining present: true\n";
        assert_eq!(percentage(report), Some(87));
        assert_eq!(percentage("Now drawing from 'AC Power'\n"), None);
    }
}
