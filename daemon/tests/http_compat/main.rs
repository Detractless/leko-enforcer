#[path = "../test_daemon/mod.rs"]
mod test_daemon;

#[tokio::test]
async fn http_and_sse_endpoints_match_extension_contract() {
    let tmp = tempfile::tempdir().unwrap();
    let base = test_daemon::serve(tmp.path().join("settings.zip"), tmp.path()).await;
    let client = reqwest::Client::new();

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
