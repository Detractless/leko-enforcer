//! The `chosenModel` choice in `pill-config.json`: Instant, Claude, Gemini or Codex.
//!
//! Reading never writes. A config that is missing, empty, corrupt or without a good value means
//! Instant. Saving keeps every other key (unknown ones too) and replaces the file with a temp file
//! and a rename; an empty or corrupt config is left as it is.

use std::fs;
use std::io::Write;
use std::path::Path;

use serde_json::{json, Value};

pub const KEY: &str = "chosenModel";
pub const INSTANT: &str = "instant";
/// The four names the bar and the settings command use.
pub const NAMES: [&str; 4] = [INSTANT, "claude", "gemini", "codex"];

/// The name a bar word picks: `model_claude` gives `claude`. Any other word gives none.
pub fn word_choice(word: &str) -> Option<&'static str> {
    let name = word.strip_prefix("model_")?;
    NAMES.iter().copied().find(|n| *n == name)
}

/// A good config object, or None for a missing, empty or corrupt file.
pub fn read_object(path: &Path) -> Option<Value> {
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str::<Value>(&raw).ok().filter(Value::is_object)
}

/// The saved choice; Instant when there is none or it is not one of the four.
pub fn load(path: &Path) -> &'static str {
    let saved = read_object(path).and_then(|cfg| cfg.get(KEY).and_then(Value::as_str).map(str::to_string));
    NAMES.iter().copied().find(|n| Some(*n) == saved.as_deref()).unwrap_or(INSTANT)
}

/// Sets one key of the config next to the others. A missing file is created holding just the key.
pub fn write_key(path: &Path, key: &str, value: Value) -> Result<(), String> {
    let mut cfg = match fs::read_to_string(path) {
        Ok(raw) => serde_json::from_str::<Value>(&raw).ok().filter(Value::is_object).ok_or("the config is empty or corrupt, left as it is")?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => json!({}),
        Err(e) => return Err(e.to_string()),
    };
    if cfg.get(key) == Some(&value) {
        return Ok(());
    }
    cfg[key] = value;
    let tmp = path.with_extension("tmp");
    let written = fs::File::create(&tmp)
        .and_then(|mut f| f.write_all(cfg.to_string().as_bytes()).and_then(|()| f.sync_all()))
        .and_then(|()| fs::rename(&tmp, path));
    written.map_err(|e| {
        let _ = fs::remove_file(&tmp);
        e.to_string()
    })
}

/// Saves the choice.
pub fn save(path: &Path, name: &str) -> Result<(), String> {
    if !NAMES.contains(&name) {
        return Err(format!("{name} is not a model"));
    }
    write_key(path, KEY, json!(name)).inspect_err(|why| eprintln!("[leko-voice] pill-config: {why}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pick_is_saved_with_every_other_key_kept_and_survives_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pill-config.json");
        fs::write(&path, r#"{"theme":"light","muteVoice":true,"modelTools":["claude"],"custom":{"a":1}}"#).unwrap();
        assert_eq!(word_choice("model_claude"), Some("claude"));
        assert_eq!(word_choice("model_instant"), Some("instant"));
        for other in ["model_", "model_smart", "model_Claude", "claude", "mute_on", "model_claude "] {
            assert_eq!(word_choice(other), None, "{other}");
        }
        save(&path, "claude").unwrap();
        save(&path, "gemini").unwrap();
        let disk: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(disk["chosenModel"], "gemini");
        assert_eq!((disk["theme"].as_str(), disk["muteVoice"].as_bool(), disk["custom"]["a"].as_i64()), (Some("light"), Some(true), Some(1)));
        assert_eq!(disk["modelTools"], json!(["claude"]));
        assert!(!path.with_extension("tmp").exists(), "no temp file is left");
        // A restart reads it back from the file alone.
        assert_eq!(load(&path), "gemini");
        assert!(save(&path, "smart").is_err());
        assert_eq!(load(&path), "gemini");
    }

    #[test]
    fn a_config_without_a_choice_or_a_broken_config_means_instant() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pill-config.json");
        assert_eq!(load(&path), "instant", "a missing file");
        let cases = [
            ("", "an empty file"),
            ("{\"theme\":\"dark\"", "half written"),
            ("[1,2]", "not an object"),
            ("{\"theme\":\"dark\"}", "no choice"),
            ("{\"chosenModel\":\"cluade\"}", "a typo"),
            ("{\"chosenModel\":5}", "a number"),
            ("{\"chosenModel\":null}", "null"),
        ];
        for (text, what) in cases {
            fs::write(&path, text).unwrap();
            assert_eq!(load(&path), "instant", "{what}");
            assert_eq!(fs::read_to_string(&path).unwrap(), text, "{what}: reading never writes");
        }
        // A broken config is not replaced by a save either.
        fs::write(&path, "{\"theme\"").unwrap();
        assert!(save(&path, "claude").is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "{\"theme\"");
        fs::write(&path, "{\"chosenModel\":\"codex\"}").unwrap();
        assert_eq!(load(&path), "codex");
    }
}
