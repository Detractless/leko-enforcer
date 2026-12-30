//! The canvas file: saved whole, never written over when it can't be read, and never lost.

use std::path::Path;

use leko_canvas::workspace_file::{Link, Saved, WorkspaceFile, FILE_NAME};
use serde_json::json;

const STAMP: &str = "2027-01-04T17:00:00+00:00";

fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().to_string()).collect();
    names.retain(|name| !name.ends_with(".lock"));
    names.sort();
    names
}

#[test]
fn a_missing_file_starts_fresh_and_a_save_comes_back() {
    let dir = tempfile::tempdir().unwrap();
    let mut file = WorkspaceFile::open(dir.path(), STAMP);
    assert!(file.notice().is_none() && file.read(Saved::Workspace).is_none());
    assert!(names(dir.path()).is_empty(), "opening alone wrote a file");
    file.keep(Saved::Workspace, json!({ "shape": 8 })).unwrap();
    file.keep(Saved::Preferences, json!({ "style": "24-hour" })).unwrap();
    file.link("rule-1", Link { rule_id: "r1".to_string(), parts: Vec::new() }).unwrap();

    let again = WorkspaceFile::open(dir.path(), STAMP);
    assert_eq!(again.read(Saved::Workspace), Some(&json!({ "shape": 8 })));
    assert_eq!(again.read(Saved::Preferences), Some(&json!({ "style": "24-hour" })));
    assert_eq!(again.links()["rule-1"].rule_id, "r1");
    assert_eq!(names(dir.path()), [FILE_NAME], "a half-written file was left behind");
}

#[test]
fn a_broken_canvas_file_is_kept_and_reported() {
    let dir = tempfile::tempdir().unwrap();
    let broken = r#"{"version":1,"workspace":{"shape":8,"spaces":[{"na"#;
    for round in 1..=2 {
        std::fs::write(dir.path().join(FILE_NAME), broken).unwrap();
        let mut file = WorkspaceFile::open(dir.path(), STAMP);
        let notice = file.notice().expect("the user is told").to_string();
        assert!(!file.saves_refused());
        file.keep(Saved::Workspace, json!({ "shape": 8 })).unwrap();
        let kept: Vec<String> = names(dir.path()).into_iter().filter(|name| name.contains("broken")).collect();
        assert_eq!(kept.len(), round, "an older kept file was written over");
        assert!(kept.iter().any(|name| notice.contains(name.as_str())), "{notice}");
        for name in kept {
            assert_eq!(std::fs::read_to_string(dir.path().join(name)).unwrap(), broken);
        }
    }
}

#[test]
fn a_file_from_a_newer_leko_is_never_written_over() {
    let dir = tempfile::tempdir().unwrap();
    let newer = r#"{"version":9,"workspace":{"later":true}}"#;
    std::fs::write(dir.path().join(FILE_NAME), newer).unwrap();
    let mut file = WorkspaceFile::open(dir.path(), STAMP);
    assert!(file.saves_refused() && file.notice().is_some());
    assert!(file.keep(Saved::Workspace, json!({})).is_err());
    assert_eq!(std::fs::read_to_string(dir.path().join(FILE_NAME)).unwrap(), newer);
}

#[test]
fn a_failed_save_says_so_and_keeps_the_old_contents() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("canvas");
    std::fs::create_dir(&folder).unwrap();
    let mut file = WorkspaceFile::open(&folder, STAMP);
    file.keep(Saved::Workspace, json!("old")).unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    let why = file.keep(Saved::Workspace, json!("new")).unwrap_err();
    assert!(why.starts_with("Your canvas could not be saved"), "{why}");
    assert_eq!(file.read(Saved::Workspace), Some(&json!("old")));
}
