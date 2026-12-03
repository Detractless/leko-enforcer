use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

use leko_daemon::workers::{WorkerConfig, WorkerPool};

#[test]
fn idle_workers_exit_prewarm_and_prespawn_in_parallel() {
    let tmp = tempfile::tempdir().unwrap();
    let mock_glide = tmp.path().join("mock-glide.sh");
    fs::write(
        &mock_glide,
        "#!/bin/sh\nwhile IFS= read -r line; do\n  echo '{\"predicted\":\"ALLOW\"}'\ndone\n",
    )
    .unwrap();
    fs::set_permissions(&mock_glide, fs::Permissions::from_mode(0o755)).unwrap();

    let warm_file = tmp.path().join("model_fp16.onnx");
    fs::write(&warm_file, vec![1u8; 2 * 1024 * 1024]).unwrap();

    let pool = WorkerPool::new(WorkerConfig {
        glide_bin: mock_glide,
        glide_ep: "cpu".to_string(),
        glide_model_dir: None,
        glide_warm_file: Some(warm_file),
        llama_bin: tmp.path().join("missing-llama"),
        llama_model: tmp.path().join("missing-model.gguf"),
        llama_port: 18999,
        idle_timeout: Duration::from_millis(120),
    });

    assert!(pool.warm_count() >= 1);
    assert!(!pool.is_glide_running());

    let res = pool
        .score_glide(&serde_json::json!({"mode":"website","text":"example"}))
        .expect("score via mock glide");
    assert_eq!(res.predicted.as_deref(), Some("ALLOW"));
    assert!(pool.is_glide_running());

    std::thread::sleep(Duration::from_millis(260));
    assert!(!pool.is_glide_running());
    assert!(pool.glide_exits() >= 1);
}

#[test]
fn real_website_verdict_block_propagates_with_nsfw_category() {
    let tmp = tempfile::tempdir().unwrap();
    let mock_glide = tmp.path().join("mock-website.sh");
    fs::write(
        &mock_glide,
        "#!/bin/sh\nwhile IFS= read -r line; do\n  echo '{\"verdict\":\"BLOCK\",\"policy_triggered\":\"nsfw\",\"scores_streaming\":[0.1,0,0],\"scores_nsfw\":[0.9,0,0],\"shadow_mode\":false,\"nsfw_overridable\":false}'\ndone\n",
    )
    .unwrap();
    fs::set_permissions(&mock_glide, fs::Permissions::from_mode(0o755)).unwrap();

    let pool = WorkerPool::new(WorkerConfig {
        glide_bin: mock_glide,
        glide_ep: "cpu".to_string(),
        glide_model_dir: None,
        glide_warm_file: None,
        llama_bin: tmp.path().join("missing-llama"),
        llama_model: tmp.path().join("missing-model.gguf"),
        llama_port: 18998,
        idle_timeout: Duration::from_millis(200),
    });
    let score = pool
        .score_glide(&serde_json::json!({"mode":"website","text":"example"}))
        .expect("real website verdict");
    assert_eq!(score.verdict.as_deref(), Some("BLOCK"));
    assert_eq!(score.policy_triggered.as_deref(), Some("nsfw"));
    let (verdict, category) = leko_daemon::evaluate::verdict_from_glide(&score);
    assert_eq!(verdict, "BLOCK");
    assert_eq!(category.as_deref(), Some("nsfw"));

    let streaming: leko_daemon::workers::GlideScore = serde_json::from_value(serde_json::json!({
        "verdict": "BLOCK", "policy_triggered": "streaming",
        "shadow_mode": false, "nsfw_overridable": false,
    }))
    .unwrap();
    let (verdict, category) = leko_daemon::evaluate::verdict_from_glide(&streaming);
    assert_eq!(verdict, "BLOCK");
    assert_eq!(category.as_deref(), Some("streaming"));
}
