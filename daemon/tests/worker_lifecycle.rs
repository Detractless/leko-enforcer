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
