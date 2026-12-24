use std::fs;
use std::path::Path;

use serde_json::{json, Value};

use crate::daily_driver::write_atomic;

pub const THEMES: [&str; 2] = ["light", "dark"];
pub const ANCHORS: [&str; 6] = [
    "bottom-center", "bottom-left", "bottom-right",
    "top-center", "top-left", "top-right",
];

pub const THREAD_CORNERS: [&str; 2] = ["bottom-right", "bottom-left"];

pub const CHOSEN_MODELS: [&str; 4] = ["instant", "claude", "gemini", "codex"];

#[derive(Clone, Debug)]
pub struct Update {
    pub value: Value,
    pub changed: bool,
    pub corrupt: bool,
    pub position_cleared: bool,
}

pub fn defaults() -> Value {
    json!({
        "theme": "dark",
        "anchor": "bottom-center",
        "quietTimer": false,
        "timerThresholdMinutes": 15,
        "threadCorner": "bottom-right",
        "chosenModel": "instant",
    })
}

pub fn validate(key: &str, raw: &str) -> Result<Value, String> {
    match key {
        "theme" if THEMES.contains(&raw) => Ok(Value::String(raw.to_string())),
        "theme" => Err(format!("Invalid theme {}. Use light or dark.", raw)),
        "anchor" if ANCHORS.contains(&raw) => Ok(Value::String(raw.to_string())),
        "anchor" => Err(format!("Invalid anchor {}.", raw)),
        "threadCorner" if THREAD_CORNERS.contains(&raw) => Ok(Value::String(raw.to_string())),
        "threadCorner" => Err(format!("Invalid thread corner {}. Use bottom-right or bottom-left.", raw)),
        "chosenModel" if CHOSEN_MODELS.contains(&raw) => Ok(Value::String(raw.to_string())),
        "chosenModel" => Err(format!("Invalid model {}. Use instant, claude, gemini or codex.", raw)),
        "quietTimer" => match raw {
            "on" => Ok(Value::Bool(true)),
            "off" => Ok(Value::Bool(false)),
            _ => Err(format!("Invalid quiet timer {}. Use on or off.", raw)),
        },
        "timerThresholdMinutes" => match raw.parse::<u64>() {
            Ok(minutes) if minutes > 0 => Ok(json!(minutes)),
            _ => Err(format!("Invalid timer threshold {}. Use a positive whole number.", raw)),
        },
        _ => Err(format!("Unsupported setting {}.", key)),
    }
}

/// The ready on-device ids of the saved model list, for `chosenModel`.
fn listed_ready_ids(value: &Value) -> Vec<String> {
    let rows = value.get("modelList").and_then(Value::as_array).cloned().unwrap_or_default();
    rows.iter()
        .filter(|r| r.get("group").and_then(Value::as_str) == Some("device") && r.get("state").and_then(Value::as_str) == Some("ready"))
        .filter_map(|r| r.get("id").and_then(Value::as_str).map(str::to_string))
        .collect()
}

fn listed_ready(value: &Value, raw: &str) -> Result<Value, String> {
    let ready = listed_ready_ids(value);
    if !raw.is_empty() && ready.iter().any(|id| id == raw) {
        return Ok(Value::String(raw.to_string()));
    }
    let mut names: Vec<String> = CHOSEN_MODELS.iter().map(|s| s.to_string()).collect();
    names.extend(ready.into_iter().filter(|id| !CHOSEN_MODELS.contains(&id.as_str())));
    let (last, rest) = names.split_last().expect("four built-in names");
    Err(format!("Invalid model {}. Use {} or {}.", raw, rest.join(", "), last))
}

pub fn read(path: &Path) -> (Value, bool) {
    let Ok(text) = fs::read_to_string(path) else {
        return (defaults(), false);
    };
    let Ok(value) = serde_json::from_str::<Value>(&text) else {
        return (defaults(), true);
    };
    if !value.is_object() {
        return (defaults(), true);
    }
    let mut merged = defaults();
    if let (Some(target), Some(base)) = (merged.as_object_mut(), value.as_object()) {
        for (key, entry) in base {
            target.insert(key.clone(), entry.clone());
        }
    }
    (merged, false)
}

pub fn update(path: &Path, key: &str, raw: &str) -> Result<Update, String> {
    let (mut value, corrupt) = read(path);
    let valid = if key == "chosenModel" && !CHOSEN_MODELS.contains(&raw) {
        listed_ready(&value, raw)?
    } else {
        validate(key, raw)?
    };
    let old_anchor = value.get("anchor").and_then(|v| v.as_str()).unwrap_or("").to_string();
    if let Some(object) = value.as_object_mut() {
        object.insert(key.to_string(), valid);
    }
    let position_cleared = key == "anchor" && old_anchor != raw;
    if position_cleared {
        let position = path.with_file_name("pill-position.json");
        if position.exists() {
            let _ = fs::remove_file(position);
        }
    }
    let bytes = serde_json::to_vec_pretty(&value).map_err(|e| e.to_string())?;
    let changed = write_atomic(path, &bytes)?;
    Ok(Update { value, changed, corrupt, position_cleared })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root(label: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("leko-pill-config-{}-{}", label, std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn unknown_keys_survive_an_atomic_update() {
        let dir = root("update");
        let path = dir.join("pill-config.json");
        fs::write(&path, r#"{"theme":"dark","custom":"keep","anchor":"top-left"}"#).unwrap();
        let result = update(&path, "theme", "light").unwrap();
        assert!(result.changed);
        assert_eq!(result.value["custom"], "keep");
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("custom"));
        let again = update(&path, "theme", "light").unwrap();
        assert!(!again.changed);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn corrupt_and_invalid_inputs_never_write() {
        let dir = root("invalid");
        let path = dir.join("pill-config.json");
        fs::write(&path, "not json").unwrap();
        let (value, corrupt) = read(&path);
        assert!(corrupt);
        assert_eq!(value["theme"], "dark");
        assert_eq!(fs::read_to_string(&path).unwrap(), "not json");
        assert!(update(&path, "theme", "blue").is_err());
        assert!(update(&path, "timerThresholdMinutes", "0").is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "not json");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn thread_corner_defaults_to_bottom_right_and_only_two_values_are_saved() {
        let dir = root("corner");
        let path = dir.join("pill-config.json");
        assert_eq!(defaults()["threadCorner"], "bottom-right");
        let old = r#"{"theme":"light","muteVoice":true,"custom":"keep"}"#;
        fs::write(&path, old).unwrap();
        assert_eq!(read(&path).0["threadCorner"], "bottom-right");
        for bad in ["top-right", "Bottom-Left", "", "left"] {
            let err = update(&path, "threadCorner", bad).unwrap_err();
            assert!(err.contains("bottom-right") && err.contains("bottom-left"), "{err}");
            assert_eq!(fs::read_to_string(&path).unwrap(), old);
        }
        let saved = update(&path, "threadCorner", "bottom-left").unwrap();
        assert!(saved.changed);
        let disk: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(disk["threadCorner"], "bottom-left");
        assert_eq!(disk["theme"], "light");
        assert_eq!(disk["muteVoice"], true);
        assert_eq!(disk["custom"], "keep");
        assert!(!update(&path, "threadCorner", "bottom-left").unwrap().changed);
        let back = update(&path, "threadCorner", "bottom-right").unwrap();
        assert_eq!(back.value["threadCorner"], "bottom-right");
        assert_eq!(back.value["custom"], "keep");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn chosen_model_defaults_to_instant_and_only_four_values_are_saved() {
        let dir = root("model");
        let path = dir.join("pill-config.json");
        assert_eq!(defaults()["chosenModel"], "instant");
        let old = r#"{"theme":"light","muteVoice":true,"custom":"keep"}"#;
        fs::write(&path, old).unwrap();
        assert_eq!(read(&path).0["chosenModel"], "instant");
        for bad in ["cluade", "Claude", "", "model_claude", "smart"] {
            let err = update(&path, "chosenModel", bad).unwrap_err();
            for word in ["instant", "claude", "gemini", "codex"] {
                assert!(err.contains(word), "{err}");
            }
            assert_eq!(fs::read_to_string(&path).unwrap(), old);
        }
        for name in ["claude", "gemini", "codex", "instant"] {
            let saved = update(&path, "chosenModel", name).unwrap();
            assert!(saved.changed, "{name}");
            let disk: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
            assert_eq!(disk["chosenModel"], name);
            assert_eq!((disk["theme"].as_str(), disk["muteVoice"].as_bool(), disk["custom"].as_str()), (Some("light"), Some(true), Some("keep")));
            assert!(!update(&path, "chosenModel", name).unwrap().changed, "{name} twice");
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn chosen_model_accepts_a_ready_listed_model_and_refuses_any_other_id() {
        let dir = root("listed");
        let path = dir.join("pill-config.json");
        let old = r#"{"theme":"light","custom":"keep","modelList":[{"id":"qwen-4","name":"Qwen 4","group":"device","state":"ready"},{"id":"gone-1","name":"Gone","group":"device","state":"missing"},{"id":"claude","name":"Claude","group":"tool","state":"ready"}]}"#;
        fs::write(&path, old).unwrap();
        for bad in ["gone-1", "nope", "", "Qwen 4"] {
            let err = update(&path, "chosenModel", bad).unwrap_err();
            for word in ["instant", "claude", "gemini", "codex", "qwen-4"] {
                assert!(err.contains(word), "{err}");
            }
            assert!(!err.contains("gone-1,") && !err.contains("or gone-1"), "{err}");
            assert_eq!(fs::read_to_string(&path).unwrap(), old);
        }
        let saved = update(&path, "chosenModel", "qwen-4").unwrap();
        assert!(saved.changed);
        let disk: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!((disk["chosenModel"].as_str(), disk["custom"].as_str(), disk["theme"].as_str()), (Some("qwen-4"), Some("keep"), Some("light")));
        assert_eq!(disk["modelList"].as_array().map(Vec::len), Some(3));
        assert!(!update(&path, "chosenModel", "qwen-4").unwrap().changed);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn anchor_change_clears_saved_position() {
        let dir = root("anchor");
        let path = dir.join("pill-config.json");
        let position = dir.join("pill-position.json");
        fs::create_dir_all(&dir).unwrap();
        fs::write(&position, "[1.0,2.0,3.0]").unwrap();
        let result = update(&path, "anchor", "top-right").unwrap();
        assert!(result.position_cleared);
        assert!(!position.exists());
        fs::write(&position, "[5.0,6.0,7.0]").unwrap();
        let other = update(&path, "quietTimer", "on").unwrap();
        assert!(!other.position_cleared);
        assert!(position.exists());
        fs::remove_dir_all(dir).unwrap();
    }
}
