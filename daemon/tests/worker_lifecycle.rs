use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

use leko_daemon::evaluate::{DaemonService, EvaluateRequest};
use leko_daemon::klm_worker::{KlmConfig, KlmWorker};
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

#[test]
fn klm_worker_lazily_spawns_summarizes_and_exits_when_idle() {
    let tmp = tempfile::tempdir().unwrap();
    let mock_klm = tmp.path().join("mock-klm.sh");
    fs::write(
        &mock_klm,
        "#!/bin/sh\nwhile IFS= read -r line; do\n  echo '{\"summary\":\"Mock KLM summary.\"}'\ndone\n",
    )
    .unwrap();
    fs::set_permissions(&mock_klm, fs::Permissions::from_mode(0o755)).unwrap();

    let model_dir = tmp.path().join("klm-1.6-chat");
    fs::create_dir_all(&model_dir).unwrap();
    fs::write(model_dir.join("model.safetensors"), vec![1u8; 2 * 1024 * 1024]).unwrap();

    let klm = KlmWorker::new(KlmConfig {
        python_bin: tmp.path().join("missing-python"),
        model_dir,
        script_override: Some(mock_klm),
        backend: "klm".to_string(),
        idle_timeout: Duration::from_millis(120),
    });
    assert!(klm.warm_count() >= 1);
    assert!(!klm.is_running());

    let summary = klm.summarize("Sample webpage text for summarization.");
    assert_eq!(summary.as_deref(), Some("Mock KLM summary."));
    assert!(klm.is_running());

    std::thread::sleep(Duration::from_millis(260));
    assert!(!klm.is_running());
    assert!(klm.exits() >= 1);
}

#[tokio::test]
async fn klm_fallback_to_lfm3_or_title_preserves_website_verdict_invariants() {
    let tmp = tempfile::tempdir().unwrap();
    let mock_glide = tmp.path().join("mock-glide-echo.sh");
    fs::write(
        &mock_glide,
        "#!/bin/sh\nwhile IFS= read -r line; do\n  echo '{\"verdict\":\"ALLOW\",\"policy_triggered\":null,\"shadow_mode\":false,\"nsfw_overridable\":false}'\ndone\n",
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
        llama_port: 18997,
        idle_timeout: Duration::from_millis(200),
    });
    let klm = KlmWorker::new(KlmConfig {
        python_bin: tmp.path().join("missing-python"),
        model_dir: tmp.path().join("missing-klm"),
        script_override: None,
        backend: "lfm3".to_string(),
        idle_timeout: Duration::from_millis(200),
    });
    assert!(!klm.is_available());
    assert!(klm.summarize("Some webpage text").is_none());

    let svc = DaemonService::with_klm(
        pool,
        klm,
        tmp.path().to_path_buf(),
        tmp.path().join("missing.mjs"),
    );
    let rec = svc
        .evaluate_page(EvaluateRequest {
            url: "https://docs.example.com/guide".to_string(),
            html: String::new(),
            title: "Docs Guide".to_string(),
            text: "Documentation ".repeat(20),
            dom_method: String::new(),
            image_b64: None,
            force_evaluate: true,
            is_test: true,
            chunks: None,
            total_extracted: 0,
            custom_rules: Vec::new(),
            custom_rule_threshold: None,
        })
        .await;
    assert_eq!(rec.verdict, "ALLOW");
    assert!(!rec.shadow_mode);
    assert!(!rec.nsfw_overridable);
}

#[tokio::test]
async fn custom_rule_block_and_allow_route_through_daemon_service() {
    let tmp = tempfile::tempdir().unwrap();
    let mock_glide = tmp.path().join("mock-glide-custom.sh");
    fs::write(
        &mock_glide,
        "#!/bin/sh\nwhile IFS= read -r line; do\n  case \"$line\" in\n    *'\"mode\":\"custom_rule\"'*)\n      case \"$line\" in\n        *'Lazada'*)\n          echo '{\"verdict\":\"BLOCK\",\"score\":0.35,\"threshold\":0.3}' ;;\n        *)\n          echo '{\"verdict\":\"ALLOW\",\"score\":0.15,\"threshold\":0.3}' ;;\n      esac\n      ;;\n    *)\n      echo '{\"verdict\":\"ALLOW\",\"policy_triggered\":null,\"shadow_mode\":false,\"nsfw_overridable\":false}' ;;\n  esac\ndone\n",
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
        llama_port: 18996,
        idle_timeout: Duration::from_secs(10),
    });
    let klm = KlmWorker::new(KlmConfig {
        python_bin: tmp.path().join("missing-python"),
        model_dir: tmp.path().join("missing-klm"),
        script_override: None,
        backend: "lfm3".to_string(),
        idle_timeout: Duration::from_secs(10),
    });
    let svc = DaemonService::with_klm(
        pool,
        klm,
        tmp.path().to_path_buf(),
        tmp.path().join("missing.mjs"),
    );

    let blocked = svc
        .evaluate_page(EvaluateRequest {
            url: "https://lazada.com.ph".to_string(),
            html: String::new(),
            title: "Lazada Online Shopping".to_string(),
            text: String::new(),
            dom_method: String::new(),
            image_b64: None,
            force_evaluate: false,
            is_test: true,
            chunks: None,
            total_extracted: 0,
            custom_rules: vec!["Block online shopping pages.".to_string()],
            custom_rule_threshold: None,
        })
        .await;
    assert_eq!(blocked.verdict, "BLOCK");
    assert_eq!(
        blocked.policy_triggered.as_deref(),
        Some("custom_rule:Block online shopping pages.")
    );
    assert!(!blocked.shadow_mode);
    assert!(!blocked.nsfw_overridable);

    let allowed = svc
        .evaluate_page(EvaluateRequest {
            url: "https://docs.python.org".to_string(),
            html: String::new(),
            title: "Python Docs".to_string(),
            text: String::new(),
            dom_method: String::new(),
            image_b64: None,
            force_evaluate: false,
            is_test: true,
            chunks: None,
            total_extracted: 0,
            custom_rules: vec!["Block online shopping pages.".to_string()],
            custom_rule_threshold: None,
        })
        .await;
    assert_eq!(allowed.verdict, "ALLOW");
    assert_eq!(allowed.policy_triggered, None);
}
