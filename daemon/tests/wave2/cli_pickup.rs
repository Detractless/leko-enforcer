//! AC-006 (custom-rules-and-mono-pill): custom rule changes made through the leko CLI on the
//! daemon's rules file reach the very next evaluate of an already running service, no restart.

use std::ffi::OsString;
use std::path::Path;

use leko_daemon::evaluate::DaemonService;
use serde_json::{json, Map, Value};

use super::mock_glide::{body_text, page, MockGlide};

/// Runs one leko command in-process on the given rules file and returns its stdout.
fn leko(store: &Path, args: &[&str]) -> String {
    let mut all: Vec<OsString> = vec![args[0].into(), "--store".into(), store.as_os_str().to_owned()];
    all.extend(args[1..].iter().map(OsString::from));
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = leko_cli::run(&all, &mut out, &mut err);
    assert_eq!(code, 0, "{:?}: {}", args, String::from_utf8_lossy(&err));
    String::from_utf8(out).unwrap()
}

/// Evaluates a fresh page (a new url and text each step, so no cached verdict hides a call)
/// and returns the rule rows of every custom_rules batch it sent, keeping only text and
/// descriptions.
async fn batches_for(service: &DaemonService, mock: &MockGlide, step: &str) -> Vec<Vec<Value>> {
    mock.clear_calls();
    let url = format!("https://pickup.test/{step}");
    service.evaluate_page(page(&url, "Pickup", &body_text(step, 30))).await;
    let keep = |row: &Value| -> Value {
        let mut kept = Map::new();
        for key in ["rule", "yes_description", "no_description"] {
            if let Some(value) = row.get(key) {
                kept.insert(key.to_string(), value.clone());
            }
        }
        Value::Object(kept)
    };
    let calls = mock.calls_in_mode("custom_rules");
    calls.iter().map(|call| call["rules"].as_array().unwrap().iter().map(keep).collect()).collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cli_custom_rule_edits_reach_the_next_evaluate_without_restart() {
    let mock = MockGlide::new();
    let path = mock.dir.path().join("rules.json");
    let service = mock.service(Some(&path));
    assert!(batches_for(&service, &mock, "before").await.is_empty(), "no rules file means no rule call");

    let shop = json!({"rule": "Block shopping pages.", "yes_description": "The page sells things"});
    let video = json!({"rule": "No video pages.", "no_description": "The page has no video"});
    leko(&path, &["add-custom-rule", "--text", "Block shopping pages.", "--yes-desc", "The page sells things", "--id", "shop"]);
    leko(&path, &["add-custom-rule", "--text", "No video pages.", "--no-desc", "The page has no video", "--id", "video"]);
    let added = batches_for(&service, &mock, "added").await;
    assert_eq!(added, vec![vec![shop.clone(), video.clone()]], "both added rules, one batch, file order");

    assert_eq!(leko(&path, &["toggle-custom-rule", "--id", "shop"]), "Turned off custom rule shop.\n");
    let paused = batches_for(&service, &mock, "paused").await;
    assert_eq!(paused, vec![vec![video.clone()]], "a rule turned off must drop out at once");

    assert_eq!(leko(&path, &["toggle-custom-rule", "--id", "shop"]), "Turned on custom rule shop.\n");
    let resumed = batches_for(&service, &mock, "resumed").await;
    assert_eq!(resumed, vec![vec![shop.clone(), video]], "a rule turned on must come back at once");

    assert_eq!(leko(&path, &["remove-custom-rule", "--id", "video"]), "Removed custom rule video.\n");
    let removed = batches_for(&service, &mock, "removed").await;
    assert_eq!(removed, vec![vec![shop]], "a removed rule must be gone at once");

    leko(&path, &["remove-custom-rule", "--id", "shop"]);
    assert!(batches_for(&service, &mock, "emptied").await.is_empty(), "no active rule means no rule call");
    assert_eq!(service.rules_file.warnings(), 0, "every file the CLI wrote must load cleanly");
}
