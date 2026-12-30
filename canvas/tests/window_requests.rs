//! The page can only ask for the things on the list, and none of them takes a path.

use std::path::Path;
use std::sync::Arc;

use leko_canvas::window::page_files::name_in;
use leko_canvas::window::window_requests::{read, Answers, Request};
use leko_canvas::workspace_file::FILE_NAME;
use leko_core::app_catalog::AppCatalog;
use leko_core::io::running_apps::FixedRunning;
use serde_json::{json, Value};

fn answers(folder: &Path) -> Answers {
    let catalog = AppCatalog::new(vec![folder.join("Applications")], Arc::new(FixedRunning(Vec::new())));
    Answers::with_catalog(folder, true, folder.to_path_buf(), catalog)
}

fn ask(answers: &mut Answers, message: Value) -> Result<Value, String> {
    let (_, request) = read(&message.to_string()).map_err(|(_, why)| why)?;
    answers.answer(request)
}

#[test]
fn unknown_requests_and_file_paths_are_refused() {
    let bad = [
        json!({ "id": 1, "ask": "read-file", "path": "/etc/hosts" }),
        json!({ "id": 1, "ask": "save-rules", "rules": [] }),
        json!({ "id": 1, "ask": "save-canvas", "key": "rules", "value": {} }),
        json!({ "id": 1, "ask": "save-canvas", "key": "../rules.json", "value": {} }),
        json!({ "id": 1, "ask": "save-canvas", "key": "workspace", "value": {}, "path": "/tmp/x" }),
        json!({ "id": 1, "ask": "export", "text": "{}", "name": "../rules.json" }),
        json!({ "id": 1, "ask": "list-apps", "folder": "/" }),
        json!({ "id": 1, "ask": "switch-rule", "uid": "a", "on": "yes" }),
        json!({ "id": 1, "ask": "remove-rule" }),
    ];
    for message in bad {
        let (id, why) = read(&message.to_string()).expect_err(&message.to_string());
        assert_eq!(id, Some(1), "the page would wait forever for {message}");
        assert!(!why.is_empty());
    }
    for text in ["", "[]", "7", "{\"id\":1", "{\"ask\":\"list-apps\"}", "{\"id\":\"1\",\"ask\":\"list-apps\"}"] {
        assert!(read(text).is_err(), "{text} was taken");
    }
    assert!(read(&format!("{{\"id\":1,\"ask\":\"export\",\"text\":\"{}\"}}", "x".repeat(33 * 1024 * 1024))).is_err());

    // Only the page's own address counts as the page.
    for address in ["https://example.com/", "leko://other/", "file:///x", "about:blank", "leko://canvas.example.com/"] {
        assert_eq!(name_in(address), None, "{address}");
    }
}

#[test]
fn every_request_on_the_list_is_understood() {
    let parts = json!([{ "type": "leko_rule", "fields": {} }]);
    for message in [
        json!({ "id": 1, "ask": "save-canvas", "key": "workspace", "value": {} }),
        json!({ "id": 2, "ask": "list-apps" }),
        json!({ "id": 3, "ask": "rule-status", "rules": [{ "uid": "a", "parts": parts }] }),
        json!({ "id": 4, "ask": "publish", "uid": "a", "parts": parts }),
        json!({ "id": 5, "ask": "switch-rule", "uid": "a", "on": true }),
        json!({ "id": 6, "ask": "remove-rule", "uid": "a" }),
        json!({ "id": 7, "ask": "start-unlock", "uid": "a" }),
        json!({ "id": 8, "ask": "start-session", "uid": "a" }),
        json!({ "id": 9, "ask": "export", "text": "{}" }),
        json!({ "id": 10, "ask": "page-error", "text": "x" }),
        json!({ "id": 11, "ask": "flush-done", "reason": "close" }),
    ] {
        assert_eq!(read(&message.to_string()).map(|(id, _)| id).ok(), message["id"].as_u64(), "{message}");
    }
    assert!(matches!(read(r#"{"id":2,"ask":"list-apps"}"#), Ok((2, Request::ListApps {}))));
}

#[test]
fn the_canvas_is_saved_and_the_next_page_starts_with_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut desk = answers(dir.path());
    let board = json!({ "shape": 8, "note": "</script>\u{2028}" });
    ask(&mut desk, json!({ "id": 1, "ask": "save-canvas", "key": "workspace", "value": board })).unwrap();
    assert!(dir.path().join(FILE_NAME).is_file());
    let script = answers(dir.path()).start_state();
    let state: Value = serde_json::from_str(script.strip_prefix("window.lekoStart=").unwrap().trim_end_matches(';')).unwrap();
    assert_eq!((&state["workspace"], &state["practice"], &state["savesRefused"]), (&board, &json!(true), &json!(false)));
    assert_eq!(state["enforced"], json!([]));
    assert!(!dir.path().join("rules.json").exists(), "drawing alone wrote the rules file");
}

#[test]
fn an_export_never_writes_over_a_file() {
    let dir = tempfile::tempdir().unwrap();
    let mut desk = answers(dir.path());
    std::fs::write(dir.path().join("Leko-rules.json"), "mine").unwrap();
    let export = |desk: &mut Answers| ask(desk, json!({ "id": 1, "ask": "export", "text": "{\"spaces\":[]}" }));
    assert_eq!(export(&mut desk), Ok(json!("Leko-rules-2.json")));
    assert_eq!(export(&mut desk), Ok(json!("Leko-rules-3.json")));
    assert_eq!(std::fs::read_to_string(dir.path().join("Leko-rules.json")).unwrap(), "mine");
    assert!(ask(&mut desk, json!({ "id": 1, "ask": "export", "text": "not json" })).is_err());
}
