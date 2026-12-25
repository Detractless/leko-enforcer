use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::corner_column::Corner;
use crate::native::model_strip::strip_lists::ModelChoice;
use crate::native::settings_pages::page_rows::TimeChoice;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TimerUpdate {
    Start(String),
    Stop,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PillSettings {
    pub theme: String,
    pub anchor: String,
    pub quiet: bool,
    pub threshold_minutes: u64,
    /// The voice service saves this; the pill only reads it.
    pub mute_voice: bool,
    /// Which bottom corner the chat column opens in; anything unknown means bottom-right.
    pub thread_corner: Corner,
    /// The model the strip shows and the tools that are set up; the pill only reads them.
    pub models: ModelChoice,
    /// How times read; the voice saves it as `timeStyle`, and a missing or unknown word means "Same as my Mac".
    pub time_style: TimeChoice,
}

impl Default for PillSettings {
    fn default() -> Self {
        Self {
            theme: "dark".to_string(),
            anchor: "bottom-center".to_string(),
            quiet: false,
            threshold_minutes: 15,
            mute_voice: false,
            thread_corner: Corner::default(),
            models: ModelChoice::default(),
            time_style: TimeChoice::default(),
        }
    }
}

impl PillSettings {
    pub fn from_value(value: &serde_json::Value) -> Self {
        let defaults = Self::default();
        Self {
            theme: value.get("theme").and_then(|v| v.as_str()).unwrap_or(&defaults.theme).to_string(),
            anchor: value.get("anchor").and_then(|v| v.as_str()).unwrap_or(&defaults.anchor).to_string(),
            quiet: value.get("quietTimer").and_then(|v| v.as_bool()).unwrap_or(defaults.quiet),
            threshold_minutes: value.get("timerThresholdMinutes").and_then(|v| v.as_u64()).unwrap_or(defaults.threshold_minutes),
            mute_voice: value.get("muteVoice").and_then(|v| v.as_bool()).unwrap_or(defaults.mute_voice),
            thread_corner: Corner::parse(value.get("threadCorner").and_then(|v| v.as_str())),
            models: ModelChoice::from_value(value),
            time_style: TimeChoice::from_saved(value.get("timeStyle").and_then(|v| v.as_str()).unwrap_or("")),
        }
    }
}

pub fn now_epoch_seconds() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
}

pub fn try_read_config(app_support: &Path) -> Option<PillSettings> {
    let text = fs::read_to_string(app_support.join("pill-config.json")).ok()?;
    if text.trim().is_empty() {
        return None;
    }
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    if !value.is_object() {
        return None;
    }
    Some(PillSettings::from_value(&value))
}

pub fn read_config(app_support: &Path) -> PillSettings {
    try_read_config(app_support).unwrap_or_default()
}

pub fn read_timer_threshold(app_support: &Path) -> u64 {
    read_config(app_support).threshold_minutes
}

pub fn epoch_from_rfc3339(text: &str) -> Option<f64> {
    let digits: Vec<i64> = text
        .split(|c: char| !c.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.parse::<i64>().ok())
        .collect();
    if digits.len() < 6 {
        return None;
    }
    let year = digits[0];
    let month = digits[1] as u64;
    let day = digits[2] as u64;
    let adjusted = if month <= 2 { year - 1 } else { year };
    let era = if adjusted >= 0 { adjusted } else { adjusted - 399 } / 400;
    let yoe = adjusted - era * 400;
    let mp = if month > 2 { month - 3 } else { month + 9 } as i64;
    let doy = (153 * mp + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    let seconds = digits[3] * 3600 + digits[4] * 60 + digits[5];
    Some((days * 86400 + seconds) as f64)
}

pub fn pass_seconds(app_support: &Path, now_epoch: f64) -> Option<u64> {
    let path = app_support.join("rules.pass-state.json");
    let text = fs::read_to_string(path).unwrap_or_default();
    let value: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
    let passes = value.get("passes")?.as_object()?;
    let mut best: Option<u64> = None;
    for pass in passes.values() {
        if let Some(earned) = pass.get("earned_at").and_then(|v| v.as_str()) {
            if let Some(started) = epoch_from_rfc3339(earned) {
                let rem = 60.0 - (now_epoch - started);
                if rem > 0.0 {
                    let secs = rem as u64;
                    best = Some(best.map(|b| b.min(secs)).unwrap_or(secs));
                }
            }
        }
    }
    best.filter(|s| *s > 0)
}

pub fn usage_seconds(app_support: &Path, now_epoch: f64) -> Option<u64> {
    let path = app_support.join("pill-events.json");
    let text = fs::read_to_string(path).ok()?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    let secs = value.get("usage_timer_seconds")?.as_u64()?;
    if let Some(at_str) = value.get("at").and_then(|v| v.as_str()) {
        if let Some(at_epoch) = epoch_from_rfc3339(at_str) {
            if now_epoch - at_epoch > 15.0 {
                return None;
            }
        }
    }
    Some(secs)
}

pub fn poll_active_seconds(app_support: &Path, now_epoch: f64) -> Option<u64> {
    let pass = pass_seconds(app_support, now_epoch);
    let usage = usage_seconds(app_support, now_epoch);
    match (pass, usage) {
        (Some(p), Some(u)) => Some(p.min(u)),
        (Some(p), None) => Some(p),
        (None, Some(u)) => Some(u),
        (None, None) => None,
    }
}

pub fn format_mm_ss(seconds: u64) -> String {
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

pub fn poll_step_with_threshold(
    quiet_timer: bool,
    threshold_minutes: u64,
    was_active: &mut bool,
    app_support: &Path,
    now_epoch: f64,
) -> Option<TimerUpdate> {
    if !quiet_timer {
        if *was_active {
            *was_active = false;
            return Some(TimerUpdate::Stop);
        }
        return None;
    }
    let max_secs = threshold_minutes.saturating_mul(60);
    let within = poll_active_seconds(app_support, now_epoch).filter(|secs| *secs > 0 && *secs <= max_secs);
    match within {
        Some(secs) => {
            *was_active = true;
            Some(TimerUpdate::Start(format_mm_ss(secs)))
        }
        None if *was_active => {
            *was_active = false;
            Some(TimerUpdate::Stop)
        }
        None => None,
    }
}

pub fn poll_step(
    quiet_timer: bool,
    was_active: &mut bool,
    app_support: &Path,
    now_epoch: f64,
) -> Option<TimerUpdate> {
    let threshold = read_timer_threshold(app_support);
    poll_step_with_threshold(quiet_timer, threshold, was_active, app_support, now_epoch)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::model_strip::strip_lists::Model;

    #[test]
    fn poll_step_tracks_usage_and_emits_stop() {
        let dir = std::env::temp_dir().join(format!("leko-timer-poll-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let defaults = read_config(&dir);
        assert!(!defaults.quiet);
        assert_eq!(defaults.theme, "dark");
        assert_eq!(defaults.anchor, "bottom-center");
        assert_eq!(defaults.threshold_minutes, 15);
        assert_eq!(read_timer_threshold(&dir), 15);

        fs::write(dir.join("pill-config.json"), r#"{"quietTimer":true,"timerThresholdMinutes":15,"theme":"light","anchor":"top-right"}"#).unwrap();
        let settings = read_config(&dir);
        assert!(settings.quiet);
        assert_eq!(settings.theme, "light");
        assert_eq!(settings.anchor, "top-right");
        assert_eq!(settings.threshold_minutes, 15);

        let now = epoch_from_rfc3339("2026-01-01T12:00:05Z").unwrap();
        fs::write(
            dir.join("pill-events.json"),
            r#"{"version":1,"event":"tick","usage_timer_seconds":1200,"at":"2026-01-01T12:00:00Z"}"#,
        ).unwrap();
        let mut active = false;
        assert_eq!(poll_step(settings.quiet, &mut active, &dir, now), None);

        fs::write(
            dir.join("pill-events.json"),
            r#"{"version":1,"event":"tick","usage_timer_seconds":252,"at":"2026-01-01T12:00:00Z"}"#,
        ).unwrap();
        assert_eq!(poll_step(settings.quiet, &mut active, &dir, now), Some(TimerUpdate::Start("04:12".to_string())));
        assert!(active);

        fs::write(
            dir.join("pill-events.json"),
            r#"{"version":1,"event":"tick","usage_timer_seconds":null,"at":"2026-01-01T12:00:06Z"}"#,
        ).unwrap();
        assert_eq!(poll_step(settings.quiet, &mut active, &dir, now + 1.0), Some(TimerUpdate::Stop));
        assert!(!active);
        assert_eq!(poll_step(settings.quiet, &mut active, &dir, now + 2.0), None);

        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_config_without_thread_corner_or_a_broken_config_means_bottom_right() {
        let dir = std::env::temp_dir().join(format!("leko-timer-corner-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("pill-config.json");

        assert_eq!(read_config(&dir).thread_corner, Corner::BottomRight);
        assert!(!path.exists(), "reading a missing file must not create it");

        let old = br#"{"theme":"light","anchor":"top-left","muteVoice":true}"#;
        fs::write(&path, old).unwrap();
        let settings = read_config(&dir);
        assert_eq!(settings.thread_corner, Corner::BottomRight);
        assert_eq!(settings.theme, "light");
        assert_eq!(settings.anchor, "top-left");
        assert!(settings.mute_voice);
        assert_eq!(fs::read(&path).unwrap(), old);

        let left = br#"{"threadCorner":"bottom-left"}"#;
        fs::write(&path, left).unwrap();
        assert_eq!(read_config(&dir).thread_corner, Corner::BottomLeft);
        assert_eq!(fs::read(&path).unwrap(), left);

        for bytes in [&b""[..], &b"{not json"[..], &br#"{"threadCorner":"top-right"}"#[..]] {
            fs::write(&path, bytes).unwrap();
            assert_eq!(read_config(&dir).thread_corner, Corner::BottomRight);
            assert_eq!(fs::read(&path).unwrap(), bytes, "reading never overwrites the file");
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_config_without_a_chosen_model_or_with_a_broken_one_means_instant() {
        let dir = std::env::temp_dir().join(format!("leko-timer-model-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("pill-config.json");
        let instant = |s: &PillSettings| (s.models.shown(), s.models.tools.clone());
        // No such keys, a missing file, an empty file and a corrupt file: Instant, no tool set up.
        assert_eq!(instant(&read_config(&dir)), (Model::Instant, vec![]), "a missing file");
        for bytes in [&b""[..], &b"{not json"[..], &br#"{"theme":"light","muteVoice":true}"#[..], &b"[]"[..]] {
            fs::write(&path, bytes).unwrap();
            assert_eq!(instant(&read_config(&dir)), (Model::Instant, vec![]), "{}", String::from_utf8_lossy(bytes));
            assert_eq!(fs::read(&path).unwrap(), bytes, "reading never overwrites the file");
        }
        // A hand-typed value, and a list that is only text, are not taken.
        for text in [r#"{"chosenModel":"gpt","modelTools":["claude"]}"#, r#"{"chosenModel":"claude","modelTools":"claude"}"#, r#"{"chosenModel":7,"modelTools":[3,"gpt"]}"#] {
            fs::write(&path, text).unwrap();
            let s = read_config(&dir);
            assert_eq!(s.models.shown(), Model::Instant, "{text}");
            assert!(s.models.tools.iter().all(|m| *m != Model::Instant) && !s.models.is_set_up(Model::Gemini), "{text}");
            assert_eq!(fs::read_to_string(&path).unwrap(), text);
        }
        // A chosen tool that is not set up shows as Instant; once it is in the list it shows.
        fs::write(&path, r#"{"chosenModel":"claude","modelTools":["codex"]}"#).unwrap();
        let s = read_config(&dir);
        assert_eq!((s.models.chosen, s.models.shown()), (Model::Claude, Model::Instant));
        fs::write(&path, r#"{"chosenModel":"claude","modelTools":["claude","codex"]}"#).unwrap();
        assert_eq!(read_config(&dir).models.shown(), Model::Claude);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn corrupt_config_keeps_defaults_without_overwriting_file() {
        let dir = std::env::temp_dir().join(format!("leko-timer-corrupt-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let corrupt = b"{not json";
        fs::write(dir.join("pill-config.json"), corrupt).unwrap();
        assert_eq!(try_read_config(&dir), None);
        let config = read_config(&dir);
        assert_eq!(config, PillSettings::default());
        assert_eq!(fs::read(dir.join("pill-config.json")).unwrap(), corrupt);
        fs::remove_dir_all(dir).unwrap();
    }
}
