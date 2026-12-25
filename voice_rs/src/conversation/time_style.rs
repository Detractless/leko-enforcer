//! The `timeStyle` choice in `pill-config.json` and the one answer every time word asks: 12-hour or
//! 24-hour right now. The file is read for every answer, so a new choice needs no restart. A missing
//! file, a missing key or a word nobody knows means "Same as my Mac".

use std::cell::Cell;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::model_choice::chosen_model::write_key;
use crate::times_and_lists::mac_clock_style;

pub const KEY: &str = "timeStyle";

/// Whether a model is told times in the style the user chose. When a test with the local model shows
/// it reads worse that way, this is the one place to set to false: models then read 24-hour.
const MODELS_FOLLOW_THE_USER: bool = true;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeStyle {
    SameAsMac,
    Hour12,
    Hour24,
}

/// The word saved in the file, the word the pill sends is `time_style_` and this.
const CHOICES: [(&str, TimeStyle); 3] = [("mac", TimeStyle::SameAsMac), ("12h", TimeStyle::Hour12), ("24h", TimeStyle::Hour24)];

impl TimeStyle {
    pub fn from_saved(word: &str) -> TimeStyle {
        CHOICES.iter().find(|(saved, _)| *saved == word).map_or(TimeStyle::SameAsMac, |(_, style)| *style)
    }
}

/// The choice in the config at `path`.
pub fn load(path: &Path) -> TimeStyle {
    let config = std::fs::read_to_string(path).ok().and_then(|raw| serde_json::from_str::<Value>(&raw).ok());
    config.as_ref().and_then(|config| config.get(KEY)).and_then(Value::as_str).map_or(TimeStyle::SameAsMac, TimeStyle::from_saved)
}

/// True for `time_style_mac`, `time_style_12h` and `time_style_24h`.
pub fn is_word(word: &str) -> bool {
    word.strip_prefix("time_style_").is_some_and(|saved| CHOICES.iter().any(|(known, _)| *known == saved))
}

/// Saves the choice of a pill word next to the other keys, whole or not at all.
pub fn apply(word: &str, path: &Path) {
    let Some(saved) = word.strip_prefix("time_style_").filter(|_| is_word(word)) else { return };
    if let Err(why) = write_key(path, KEY, json!(saved)) {
        eprintln!("[leko-voice] pill-config: {why}");
    }
}

fn config_path() -> PathBuf {
    leko_core::store::default_pill_config_dir().join("pill-config.json")
}

/// 24-hour for a style and for the Mac's own choice.
pub fn resolve(style: TimeStyle, mac_is_24h: bool) -> bool {
    match style {
        TimeStyle::Hour12 => false,
        TimeStyle::Hour24 => true,
        TimeStyle::SameAsMac => mac_is_24h,
    }
}

thread_local! {
    static FOR_A_MODEL: Cell<bool> = const { Cell::new(false) };
    static PRETENDED: Cell<Option<(TimeStyle, bool)>> = const { Cell::new(None) };
}

/// While it lives, this thread reads `style` and the given choice of the Mac instead of the config
/// file and the real Mac. For tests, which must not depend on the Mac they run on.
pub struct Pretending(Option<(TimeStyle, bool)>);

pub fn pretend(style: TimeStyle, mac_is_24h: bool) -> Pretending {
    Pretending(PRETENDED.replace(Some((style, mac_is_24h))))
}

impl Drop for Pretending {
    fn drop(&mut self) {
        PRETENDED.set(self.0);
    }
}

/// True when times read 24-hour right now.
pub fn use_24h() -> bool {
    if FOR_A_MODEL.get() && !MODELS_FOLLOW_THE_USER {
        return true;
    }
    let (style, mac) = PRETENDED.get().unwrap_or_else(|| (load(&config_path()), mac_clock_style::mac_is_24h()));
    resolve(style, mac)
}

/// Runs `build` with every time in it written the way a model is told.
pub fn for_a_model<T>(build: impl FnOnce() -> T) -> T {
    let before = FOR_A_MODEL.replace(true);
    let built = build();
    FOR_A_MODEL.set(before);
    built
}

/// The chrono pattern of a time of day in the style now.
pub fn pattern() -> &'static str {
    if use_24h() { "%H:%M" } else { "%-I:%M %p" }
}

/// The pattern of a time of day in what a model reads.
pub fn model_pattern() -> &'static str {
    for_a_model(pattern)
}

/// Minutes after midnight as "17:00" or "5:00 PM"; midnight is 12:00 AM and noon is 12:00 PM.
pub fn clock(minute: u32) -> String {
    let (hour, rest) = (minute / 60, minute % 60);
    if use_24h() {
        return format!("{hour:02}:{rest:02}");
    }
    let shown = if hour % 12 == 0 { 12 } else { hour % 12 };
    format!("{shown}:{rest:02} {}", if hour % 24 < 12 { "AM" } else { "PM" })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_or_unknown_time_style_is_same_as_the_mac() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pill-config.json");
        assert_eq!(load(&path), TimeStyle::SameAsMac, "no file");
        for body in ["", "not json", "[]", "{}", r#"{"timeStyle":"banana"}"#, r#"{"timeStyle":12}"#, r#"{"timeStyle":null}"#] {
            std::fs::write(&path, body).unwrap();
            assert_eq!(load(&path), TimeStyle::SameAsMac, "{body}");
        }
        // An odd word never stops a save of a good one, and the other keys stay as they were.
        std::fs::write(&path, r#"{"timeStyle":"banana","chosenModel":"claude","muteVoice":true,"theme":"light"}"#).unwrap();
        apply("time_style_24h", &path);
        let disk: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!((disk["timeStyle"].as_str(), disk["chosenModel"].as_str(), disk["muteVoice"].as_bool(), disk["theme"].as_str()), (Some("24h"), Some("claude"), Some(true), Some("light")));
        assert_eq!(load(&path), TimeStyle::Hour24);
        assert!(!path.with_extension("tmp").exists(), "no temp file is left");
        // A word that is not a choice, and a file that is not a config, change nothing.
        apply("time_style_banana", &path);
        assert_eq!(load(&path), TimeStyle::Hour24);
        std::fs::write(&path, "oops").unwrap();
        apply("time_style_12h", &path);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "oops");
    }

    #[test]
    fn the_mac_decides_only_for_same_as_my_mac() {
        assert!(resolve(TimeStyle::SameAsMac, true) && !resolve(TimeStyle::SameAsMac, false));
        assert!(!resolve(TimeStyle::Hour12, true) && resolve(TimeStyle::Hour24, false));
        assert!(is_word("time_style_mac") && is_word("time_style_12h") && is_word("time_style_24h"));
        assert!(!is_word("time_style_") && !is_word("time_style_12") && !is_word("model_claude"));
    }
}
