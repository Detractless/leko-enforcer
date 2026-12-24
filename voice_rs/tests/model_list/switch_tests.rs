//! The switch words and connect: hide, show, the picked model, an unknown id and the set-up page.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use leko_voice::model_choice::chosen_model::load;
use leko_voice::model_choice::model_actions::apply_with;
use leko_voice::model_choice::model_setup::{forget_recent, page_of};
use serde_json::json;

use crate::scripted_thread::serial;
use crate::{disk, good_folder, only, states};

fn setup(extra: &str) -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("pill-config.json");
    std::fs::write(&path, format!(r#"{{"theme":"dark","muteVoice":false{extra}}}"#)).unwrap();
    let dir = good_folder(root.path());
    (root, path, dir)
}

pub fn hiding_the_picked_model_moves_the_pick_and_an_unknown_id_changes_nothing() {
    let (root, path, dir) = setup(r#","chosenModel":"claude""#);
    let look = only(&["claude", "codex"]);
    assert!(apply_with("hide_model_claude", &path, &dir, &look));
    let cfg = disk(&path);
    assert_eq!(cfg["hiddenModels"], json!(["claude"]));
    assert_eq!(load(&path), "instant", "the pick moved to the first shown ready model");
    assert_eq!((cfg["theme"].as_str(), cfg["muteVoice"].as_bool()), (Some("dark"), Some(false)), "other keys stay");
    // Show puts it back; the pick stays where it is.
    apply_with("show_model_claude", &path, &dir, &look);
    assert_eq!(disk(&path)["hiddenModels"], json!([]));
    assert_eq!(load(&path), "instant");
    // An id that is not in the list changes nothing.
    let before = std::fs::read(&path).unwrap();
    for word in ["hide_model_nothing", "show_model_", "hide_model_../claude", "connect_model_instant", "hide_model_Claude"] {
        apply_with(word, &path, &dir, &look);
        assert_eq!(std::fs::read(&path).unwrap(), before, "{word}");
    }
    // The last shown ready model stays on.
    apply_with("hide_model_codex", &path, &dir, &look);
    apply_with("hide_model_claude", &path, &dir, &look);
    assert_eq!(disk(&path)["hiddenModels"], json!(["codex", "claude"]));
    apply_with("hide_model_instant", &path, &dir, &look);
    assert_eq!(disk(&path)["hiddenModels"], json!(["codex", "claude"]), "the last one cannot be hidden");
    drop(root);
}

/// A stand-in for `open` that writes each address it is given on a line of a file.
fn stand_in(root: &Path) -> std::path::PathBuf {
    let script = root.join("fake-open");
    let log = root.join("opened");
    std::fs::write(&script, format!("#!/bin/sh\necho \"$1\" >> \"{}\"\n", log.display())).unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    script
}

pub fn connect_looks_again_and_opens_the_set_up_page_only_when_the_tool_is_missing() {
    let _lock = serial();
    let (root, path, dir) = setup("");
    let script = stand_in(root.path());
    std::env::set_var("LEKO_OPEN_COMMAND", &script);
    forget_recent();
    let opened = || std::fs::read_to_string(root.path().join("opened")).unwrap_or_default();
    // Still missing: the page opens, once even after two taps.
    apply_with("connect_model_claude", &path, &dir, &only(&[]));
    apply_with("connect_model_claude", &path, &dir, &only(&[]));
    assert_eq!(opened(), format!("{}\n", page_of("claude").unwrap()), "one fixed address, once");
    assert_eq!(states(&path)[1], ("claude".to_string(), "connect".to_string()));
    // Found on the second look: the row is ready and nothing opens.
    forget_recent();
    apply_with("connect_model_claude", &path, &dir, &only(&["claude"]));
    assert_eq!(states(&path)[1], ("claude".to_string(), "ready".to_string()));
    assert_eq!(opened().lines().count(), 1, "no second page");
    // A word with a made-up id opens nothing.
    apply_with("connect_model_https://example.com", &path, &dir, &only(&[]));
    assert_eq!(opened().lines().count(), 1);
    std::env::remove_var("LEKO_OPEN_COMMAND");
}
