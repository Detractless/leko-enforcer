//! The written list: its order and states, the folder check, the tool search, the rename and the
//! broken file.

use std::os::unix::fs::MetadataExt;

use leko_voice::model_choice::model_list::{device_ready, refresh_with};
use leko_voice::model_choice::model_tools::settings_for;
use serde_json::json;

use crate::{disk, good_folder, only, states};

pub fn the_voice_service_writes_the_ordered_model_list_with_one_state_each() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("pill-config.json");
    let dir = good_folder(root.path());
    refresh_with(&path, &dir, &only(&["claude"]));
    let list = disk(&path)["modelList"].clone();
    let rows: Vec<(&str, &str, &str, &str)> = list.as_array().unwrap().iter()
        .map(|e| (e["id"].as_str().unwrap(), e["name"].as_str().unwrap(), e["group"].as_str().unwrap(), e["state"].as_str().unwrap())).collect();
    assert_eq!(rows, [
        ("instant", "Instant", "device", "ready"),
        ("claude", "Claude", "tool", "ready"),
        ("gemini", "Gemini", "tool", "connect"),
        ("codex", "Codex", "tool", "connect"),
    ]);
    // A look again with nothing there changes every state, in the same order.
    refresh_with(&path, &root.path().join("no-such-folder"), &only(&[]));
    let again = states(&path);
    assert_eq!(again.iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(), ["instant", "claude", "gemini", "codex"]);
    assert_eq!(again.iter().map(|(_, s)| s.as_str()).collect::<Vec<_>>(), ["missing", "connect", "connect", "connect"]);
}

pub fn an_empty_or_half_filled_model_folder_is_missing_and_the_check_loads_nothing() {
    let root = tempfile::tempdir().unwrap();
    assert!(!device_ready(&root.path().join("absent")), "a folder that is not there");
    let empty = root.path().join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    assert!(!device_ready(&empty), "an empty folder");
    let half = good_folder(&root.path().join("half"));
    std::fs::remove_file(half.join("model.onnx")).unwrap();
    assert!(!device_ready(&half), "a folder with the weights gone");
    let no_manifest = good_folder(&root.path().join("nomanifest"));
    std::fs::remove_file(no_manifest.join("manifest.json")).unwrap();
    assert!(!device_ready(&no_manifest), "a folder with no manifest");
    let cut = good_folder(&root.path().join("cut"));
    std::fs::remove_file(cut.join("tokenizer.json")).unwrap();
    assert!(!device_ready(&cut), "a folder with the tokenizer gone");
    // The weights of the good folder are four bytes of nothing: loading them as a model would fail,
    // so a "ready" answer shows the check only read the files, and it changed none.
    let good = good_folder(&root.path().join("good"));
    let before = std::fs::read(good.join("model.onnx")).unwrap();
    assert!(device_ready(&good));
    assert_eq!(std::fs::read(good.join("model.onnx")).unwrap(), before);
    let path = root.path().join("pill-config.json");
    refresh_with(&path, &empty, &only(&[]));
    assert_eq!(states(&path)[0], ("instant".to_string(), "missing".to_string()));
}

pub fn a_tool_that_is_not_found_is_connect_and_a_found_one_is_ready() {
    // The tool the app starts for Gemini is the `agy` command, not `gemini`.
    for (tool, command) in [("claude", "claude"), ("gemini", "agy"), ("codex", "codex")] {
        assert_eq!(settings_for(tool).unwrap().command, command, "{tool}");
    }
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("pill-config.json");
    refresh_with(&path, &root.path().join("none"), &only(&["gemini", "codex"]));
    let tools: Vec<(String, String)> = states(&path).into_iter().skip(1).collect();
    assert_eq!(tools, [("claude".into(), "connect".into()), ("gemini".into(), "ready".into()), ("codex".into(), "ready".into())]);
    assert_eq!(disk(&path)["modelTools"], json!(["gemini", "codex"]), "the older tool list is kept in step");
}

pub fn the_list_is_saved_by_rename_and_keeps_every_other_key() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("pill-config.json");
    std::fs::write(&path, r#"{"theme":"light","muteVoice":true,"chosenModel":"claude","custom":{"a":[1,2]},"hiddenModels":["codex"]}"#).unwrap();
    let before = std::fs::metadata(&path).unwrap().ino();
    refresh_with(&path, &root.path().join("none"), &only(&["claude"]));
    let cfg = disk(&path);
    assert_eq!((cfg["theme"].as_str(), cfg["muteVoice"].as_bool(), cfg["chosenModel"].as_str()), (Some("light"), Some(true), Some("claude")));
    assert_eq!((cfg["custom"].clone(), cfg["hiddenModels"].clone()), (json!({"a": [1, 2]}), json!(["codex"])));
    assert!(cfg["modelList"].is_array());
    assert_ne!(std::fs::metadata(&path).unwrap().ino(), before, "a new file was renamed into place");
    let leftovers: Vec<_> = std::fs::read_dir(root.path()).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.ends_with(".tmp")).collect();
    assert!(leftovers.is_empty(), "no side file is left: {leftovers:?}");
}

pub fn a_broken_settings_file_is_reported_in_one_line_and_never_overwritten() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("pill-config.json");
    // A missing file is created.
    assert!(leko_voice::model_choice::model_list::config_ok(&path));
    refresh_with(&path, &root.path().join("none"), &only(&[]));
    assert!(path.exists() && disk(&path)["modelList"].is_array());
    for broken in ["", "{\"theme\":\"dark\"", "[1,2]", "not json"] {
        std::fs::write(&path, broken).unwrap();
        assert!(!leko_voice::model_choice::model_list::config_ok(&path), "{broken:?} is reported");
        let list = refresh_with(&path, &root.path().join("none"), &only(&["claude"]));
        assert_eq!(list.len(), 4, "the app still has its list in memory");
        for word in ["check_models", "hide_model_claude", "show_model_claude", "connect_model_codex"] {
            leko_voice::model_choice::model_actions::apply_with(word, &path, &root.path().join("none"), &only(&["claude"]));
        }
        assert_eq!(std::fs::read_to_string(&path).unwrap(), broken, "{broken:?} is left byte for byte");
    }
}
