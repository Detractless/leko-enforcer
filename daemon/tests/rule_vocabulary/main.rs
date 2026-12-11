use std::sync::Arc;
use std::time::Duration;

use leko_daemon::evaluate::{DaemonService, EvaluationRecord};
use leko_daemon::policy::{build_v2_policy, HandoffDebouncer};
use leko_daemon::server::{build_router, AppState};
use leko_daemon::workers::{WorkerConfig, WorkerPool};
use serde_json::{json, Value};

fn rules_file(dir: &std::path::Path) -> std::path::PathBuf {
    let path = dir.join("rules.json");
    let sample = serde_json::to_value(leko_core::domain::pack_rule("games", "gaming", "2026-01-01T00:00:00Z")).unwrap();
    let make = |id: &str, name: &str, target: Value| {
        let mut row = sample.clone();
        row["id"] = json!(id);
        row["name"] = json!(name);
        row["target"] = target;
        row
    };
    let rules = vec![
        make("r1", "No news", json!({"kind": "specific_websites", "sites": ["news.example"]})),
        make("r2", "Study", json!({"kind": "allow_only_websites", "allowed_sites": ["notes.example"], "allowed_topics": []})),
    ];
    std::fs::write(&path, json!({"version": 1, "rules": rules}).to_string()).unwrap();
    path
}

async fn serve(dir: &std::path::Path) -> String {
    let cfg = WorkerConfig {
        glide_bin: dir.join("missing-glide"),
        glide_warm_file: None,
        idle_timeout: Duration::from_secs(60),
        ..WorkerConfig::default()
    };
    let state = Arc::new(AppState {
        port: 0,
        settings_path: rules_file(dir),
        handoff_path: dir.join("block-handoff.json"),
        handoff: HandoffDebouncer::default(),
        service: DaemonService::new(WorkerPool::new(cfg), dir.join("runtime"), None),
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, build_router(state)).await;
    });
    format!("http://{addr}")
}

/// AC-010: "the extension policy sends old and new keys with the same values"
#[tokio::test]
async fn the_extension_policy_sends_old_and_new_keys_with_the_same_values() {
    let dir = tempfile::tempdir().unwrap();
    let base = serve(dir.path()).await;
    let policy: Value = reqwest::get(format!("{base}/api/policy")).await.unwrap().json().await.unwrap();
    for (old, new) in [("blocked", "enforced_sites"), ("allow_only", "allow_only_websites"), ("allowed", "allowed_sites")] {
        assert!(policy.get(old).is_some() && policy.get(new).is_some(), "{old} or {new} is missing");
        assert_eq!(policy[old], policy[new], "{old} and {new} differ");
    }
    assert!(policy["version"].is_string());
    let site = &policy["blocked"][0];
    assert_eq!((site["domain"].as_str(), site["rule_id"].as_str()), (Some("news.example"), Some("r1")));
    for (old, new) in [("rule_title", "rule_name"), ("mechanic", "rule_kind")] {
        assert!(site[old].is_string(), "{old} is missing");
        assert_eq!(site[old], site[new], "{old} and {new} differ");
        assert_eq!(policy["allow_only"][old], policy["allow_only_websites"][new]);
    }
    assert_eq!(policy["allowed"], json!(["notes.example"]));
    assert_eq!(policy["allow_only"]["rule_id"], "r2");

    let sent: Value = reqwest::Client::new()
        .post(format!("{base}/api/evaluate"))
        .json(&json!({"url": "https://example.com", "title": "x", "is_test": true}))
        .send().await.unwrap().json().await.unwrap();
    for key in ["verdict", "domain", "shadow_mode", "policy_triggered", "rule_triggered"] {
        assert!(sent.get(key).is_some(), "{key} is missing from the evaluation");
    }
    let record = EvaluationRecord {
        url: "https://a.example".into(), domain: "a.example".into(), verdict: "BLOCK".into(),
        policy_triggered: Some("games".into()), shadow_mode: false, nsfw_overridable: false, latency_ms: 1.0, cached: false,
    };
    let wire = record.to_json();
    assert_eq!((&wire["policy_triggered"], &wire["rule_triggered"]), (&json!("games"), &json!("games")));
    assert_eq!(build_v2_policy(&dir.path().join("rules.json")).to_json(), policy);
    println!("the extension policy sends old and new keys with the same values: ok");
}

/// AC-011: "old and new rule routes give the same answer"
#[tokio::test]
async fn old_and_new_rule_routes_give_the_same_answer() {
    let dir = tempfile::tempdir().unwrap();
    let base = serve(dir.path()).await;
    let client = reqwest::Client::new();
    let old: Value = client.get(format!("{base}/api/policy-version")).send().await.unwrap().json().await.unwrap();
    let new: Value = client.get(format!("{base}/api/rules-version")).send().await.unwrap().json().await.unwrap();
    assert_eq!(old, new);
    assert!(old["version"].is_string());

    for path in ["/api/policy-events", "/api/rules-events"] {
        let response = client.get(format!("{base}{path}")).send().await.unwrap();
        assert_eq!(response.status(), 200, "{path}");
        assert_eq!(response.headers()["content-type"], "text/event-stream", "{path}");
    }

    let mut answers = Vec::new();
    for (path, domain) in [("/api/block-handoff", "one.example"), ("/api/rule-handoff", "two.example")] {
        let response = client.post(format!("{base}{path}")).json(&json!({"domain": domain, "reason": "social_media"})).send().await.unwrap();
        assert_eq!(response.status(), 200, "{path}");
        let body: Value = response.json().await.unwrap();
        answers.push((body["ok"].clone(), body["id"].is_string()));
    }
    assert_eq!(answers[0], answers[1], "the two handoff routes answered differently");
    for path in ["/api/block-handoff", "/api/rule-handoff"] {
        let bad = client.post(format!("{base}{path}")).body("{not-json").send().await.unwrap();
        assert_eq!(bad.status(), 400, "{path}");
    }
    println!("old and new rule routes give the same answer: ok");
}
