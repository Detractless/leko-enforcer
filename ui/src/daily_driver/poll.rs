use std::fs;
use std::io::{self, BufRead};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

pub use crate::daily_driver::settings_refresh::SettingsUpdate;
use crate::daily_driver::settings_refresh::{detect_changes, valid_anchor};
use crate::timer_poll::{
    now_epoch_seconds, poll_step_with_threshold, try_read_config, PillSettings, TimerUpdate,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PollSignal {
    Event(String),
    Timer(String),
    TimerStop,
    Settings(SettingsUpdate),
}

const POLL_INTERVAL_MS: u64 = 250;

pub fn keep_last_good(previous: &PillSettings, current: &PillSettings) -> PillSettings {
    let mut next = current.clone();
    if !valid_anchor(&next.anchor) {
        next.anchor = previous.anchor.clone();
    }
    if next.theme.is_empty() {
        next.theme = previous.theme.clone();
    }
    next
}

pub fn apply_change(
    previous: &PillSettings,
    current: &PillSettings,
    position_path: &Path,
) -> SettingsUpdate {
    let update = detect_changes(previous, current);
    if update.anchor.is_some() {
        let _ = crate::move_mode::clear_saved_position(position_path);
    }
    update
}

pub fn spawn_poll_thread<F>(dir: PathBuf, send: F)
where
    F: Fn(PollSignal) + Send + 'static,
{
    thread::spawn(move || {
        let mut timer_active = false;
        let mut settings = try_read_config(&dir).unwrap_or_default();
        let position_path = dir.join("pill-position.json");
        loop {
            if let Ok(text) = fs::read_to_string(dir.join("pill-events.json")) {
                let value: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
                if value.get("event").and_then(|v| v.as_str()) == Some("blocked") {
                    send(PollSignal::Event("{\"state\":\"blocked\"}".to_string()));
                }
            }
            if let Some(next) = try_read_config(&dir) {
                let next = keep_last_good(&settings, &next);
                let update = apply_change(&settings, &next, &position_path);
                settings = next;
                if update != SettingsUpdate::default() {
                    send(PollSignal::Settings(update));
                }
                match poll_step_with_threshold(
                    settings.quiet,
                    settings.threshold_minutes,
                    &mut timer_active,
                    &dir,
                    now_epoch_seconds(),
                ) {
                    Some(TimerUpdate::Start(text)) => send(PollSignal::Timer(text)),
                    Some(TimerUpdate::Stop) => send(PollSignal::TimerStop),
                    None => {}
                }
            }
            thread::sleep(Duration::from_millis(POLL_INTERVAL_MS));
        }
    });
}

pub fn maybe_probe() -> bool {
    if !std::env::args().any(|arg| arg == "--settings-probe") {
        return false;
    }
    for line in io::stdin().lock().lines() {
        let Ok(line) = line else { continue };
        let value: serde_json::Value = serde_json::from_str(&line).unwrap_or_default();
        let Some(before) = value.get("before") else { continue };
        let Some(after) = value.get("after") else { continue };
        let Some(position) = value.get("position").and_then(|v| v.as_str()) else { continue };
        let update = apply_change(
            &PillSettings::from_value(before),
            &PillSettings::from_value(after),
            &PathBuf::from(position),
        );
        println!("{}", serde_json::json!({
            "theme_script": update.theme_script,
            "quiet_script": update.quiet_script,
            "anchor_script": update.anchor_script,
            "anchor": update.anchor,
            "position_exists": PathBuf::from(position).exists(),
        }));
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchor_change_clears_position_once_and_theme_change_keeps_it() {
        let dir = std::env::temp_dir().join(format!("leko-poll-refresh-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("pill-position.json");
        const BYTES: &[u8] = b"[200,300,44]";
        fs::write(&path, BYTES).unwrap();

        let before = PillSettings::from_value(&serde_json::json!({"theme":"dark","anchor":"bottom-center"}));
        let theme = PillSettings::from_value(&serde_json::json!({"theme":"light","anchor":"bottom-center"}));
        assert_eq!(apply_change(&before, &theme, &path), SettingsUpdate {
            theme_script: Some("document.body.dataset.theme='light';".to_string()),
            ..SettingsUpdate::default()
        });
        assert_eq!(fs::read(&path).unwrap(), BYTES);

        let anchor = PillSettings::from_value(&serde_json::json!({"theme":"light","anchor":"top-left"}));
        let update = apply_change(&theme, &anchor, &path);
        assert_eq!(update.anchor.as_deref(), Some("top-left"));
        assert_eq!(path.exists(), false);

        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn invalid_anchor_keeps_last_good_snapshot() {
        let previous = PillSettings::from_value(&serde_json::json!({"theme":"dark","anchor":"bottom-right","quietTimer":true}));
        let current = PillSettings::from_value(&serde_json::json!({"theme":"dark","anchor":"nowhere","quietTimer":true}));
        let kept = keep_last_good(&previous, &current);
        assert_eq!(kept.anchor, "bottom-right");
        let path = std::env::temp_dir().join(format!("leko-poll-invalid-{}.json", std::process::id()));
        assert_eq!(apply_change(&previous, &kept, &path), SettingsUpdate::default());
    }
}
