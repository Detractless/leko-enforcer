use std::sync::Arc;
use std::time::Duration;

use leko_daemon::evaluate::DaemonService;
use leko_daemon::policy::HandoffDebouncer;
use leko_daemon::server::{build_router, AppState};
use leko_daemon::workers::{WorkerConfig, WorkerPool};

#[tokio::test]
async fn http_and_sse_endpoints_match_extension_contract() {
    let tmp = tempfile::tempdir().unwrap();
    let cfg = WorkerConfig {
        glide_bin: tmp.path().join("missing-glide"),
        llama_bin: tmp.path().join("missing-llama"),
        glide_warm_file: None,
        idle_timeout: Duration::from_secs(60),
        ..WorkerConfig::default()
    };
    let state = Arc::new(AppState {
        port: 0,
        settings_path: tmp.path().join("settings.zip"),
        handoff_path: tmp.path().join("block-handoff.json"),
        handoff: HandoffDebouncer::default(),
        service: DaemonService::new(
            WorkerPool::new(cfg),
            tmp.path().join("runtime"),
            tmp.path().join("missing.mjs"),
        ),
    });

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, build_router(state)).await;
    });

    let client = reqwest::Client::new();
    let base = format!("http://{addr}");

    let health = client.get(format!("{base}/health")).send().await.unwrap();
    assert_eq!(health.status(), 200);
    assert_eq!(
        health.headers().get("access-control-allow-origin").unwrap(),
        "*"
    );
    let h_json: serde_json::Value = health.json().await.unwrap();
    assert_eq!(h_json["status"], "ok");
    assert_eq!(h_json["service"], "wae-daemon");

    let pol: serde_json::Value = client
        .get(format!("{base}/api/policy"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(pol.get("version").is_some());
    assert!(pol.get("blocked").is_some());

    let ver: serde_json::Value = client
        .get(format!("{base}/api/policy-version"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(ver["version"], pol["version"]);

    let bad_json = client
        .post(format!("{base}/api/evaluate"))
        .body("{not-json")
        .send()
        .await
        .unwrap();
    assert_eq!(bad_json.status(), 400);
    let err_json: serde_json::Value = bad_json.json().await.unwrap();
    assert_eq!(err_json["error"], "invalid_json");

    let eval_ok: serde_json::Value = client
        .post(format!("{base}/api/evaluate"))
        .json(&serde_json::json!({"url":"https://example.com","title":"Example","is_test":true}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(eval_ok["verdict"], "ALLOW");
    assert_eq!(eval_ok["shadow_mode"], false);
    assert_eq!(eval_ok["nsfw_overridable"], false);

    let handoff: serde_json::Value = client
        .post(format!("{base}/api/block-handoff"))
        .json(&serde_json::json!({"domain":"reddit.com","reason":"social_media"}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(handoff["ok"], true);

    let next_resp = client.get(format!("{base}/bridge/next")).send().await.unwrap();
    assert_eq!(next_resp.status(), 204);
}
