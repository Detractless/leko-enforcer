#![cfg(unix)]
//! The mock workers are `#!/bin/sh` scripts made runnable with unix file modes, so this file
//! is compiled only on unix (Mac and Linux). Windows skips it.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

use leko_daemon::evaluate::{DaemonService, EvaluateRequest, GLIDE_INPUT_MAX_CHARS};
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

fn page(url: &str, title: &str, text: &str) -> EvaluateRequest {
    EvaluateRequest {
        url: url.to_string(),
        html: String::new(),
        title: title.to_string(),
        text: text.to_string(),
        dom_method: String::new(),
        image_b64: None,
        force_evaluate: true,
        is_test: true,
        chunks: None,
        total_extracted: 0,
        custom_rules: Vec::new(),
        custom_rule_threshold: None,
    }
}

#[tokio::test]
async fn facts_blob_reaches_glide_with_prefix_cap_and_short_page_title_fallback() {
    let tmp = tempfile::tempdir().unwrap();
    let seen = tmp.path().join("glide-input.jsonl");
    let mock_glide = tmp.path().join("mock-glide-record.sh");
    fs::write(
        &mock_glide,
        format!(
            "#!/bin/sh\nwhile IFS= read -r line; do\n  printf \x27%s\\n\x27 \"$line\" >> \x27{}\x27\n  echo \x27{{\"verdict\":\"ALLOW\",\"policy_triggered\":null,\"shadow_mode\":false,\"nsfw_overridable\":false}}\x27\ndone\n",
            seen.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&mock_glide, fs::Permissions::from_mode(0o755)).unwrap();

    let pool = WorkerPool::new(WorkerConfig {
        glide_bin: mock_glide,
        glide_ep: "cpu".to_string(),
        glide_model_dir: None,
        glide_warm_file: None,
        idle_timeout: Duration::from_secs(10),
    });
    // With no rule on, glide is never called, so the nsfw pack is on to reach the website check.
    let rules = tmp.path().join("rules.json");
    let nsfw = leko_core::domain::pack_rule("nsfw", leko_core::models::policy_pack("nsfw").unwrap().spoken, "2026-01-01T00:00:00Z");
    leko_core::store::save(&rules, &leko_core::store::NativeStore { version: 1, rules: vec![nsfw] }).unwrap();
    let svc = DaemonService::new(pool, tmp.path().to_path_buf(), Some(rules));

    let normal = "Documentation ".repeat(20);
    let long = "h\u{e9}llo w\u{f6}rld ".repeat(400);
    let pages = [
        page("https://docs.example.com/guide", "Docs Guide", &normal),
        page("https://tiny.example.com/", "Tiny Page", "just four short words"),
        page("https://empty.example.com/", "Empty Page", ""),
        page("https://long.example.com/", "Long Page", &long),
    ];
    for req in pages {
        let rec = svc.evaluate_page(req).await;
        assert_eq!(rec.verdict, "ALLOW");
        assert!(!rec.shadow_mode);
        assert!(!rec.nsfw_overridable);
    }

    let texts: Vec<String> = fs::read_to_string(&seen)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str::<serde_json::Value>(l).unwrap())
        .inspect(|v| assert_eq!(v["mode"], "website"))
        .map(|v| v["text"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(texts.len(), 4, "one GLiDE call per page and nothing else");
    assert_eq!(texts[0], format!("[Docs Guide | docs.example.com] {}", normal.trim()));
    assert_eq!(texts[1], "[Tiny Page | tiny.example.com] This webpage is Tiny Page");
    assert_eq!(texts[2], "[Empty Page | empty.example.com] This webpage is Empty Page");
    let prefix = "[Long Page | long.example.com] ";
    assert!(texts[3].starts_with(&format!("{prefix}h\u{e9}llo w\u{f6}rld")));
    assert_eq!(texts[3].chars().count(), GLIDE_INPUT_MAX_CHARS);
    assert!(texts[3].len() > GLIDE_INPUT_MAX_CHARS, "cut counts characters, not bytes");
    for t in &texts {
        assert_eq!(t.matches(" | ").count(), 1, "prefix appears exactly once: {t}");
        assert!(!t.contains("Summarize"));
    }
}

#[tokio::test]
async fn custom_rule_block_and_allow_route_through_daemon_service() {
    let tmp = tempfile::tempdir().unwrap();
    let seen = tmp.path().join("custom-rule-input.jsonl");
    let mock_glide = tmp.path().join("mock-glide-custom.sh");
    fs::write(
        &mock_glide,
        format!(
            "#!/bin/sh\nwhile IFS= read -r line; do\n  case \"$line\" in\n    *\x27\"mode\":\"custom_rules\"\x27*)\n      printf \x27%s\\n\x27 \"$line\" >> \x27{}\x27\n      case \"$line\" in\n        *\x27Lazada\x27*)\n          echo \x27{{\"verdict\":\"BLOCK\",\"blocked_index\":0,\"scores\":[0.85],\"thresholds\":[0.7]}}\x27 ;;\n        *)\n          echo \x27{{\"verdict\":\"ALLOW\",\"blocked_index\":null,\"scores\":[0.15],\"thresholds\":[0.7]}}\x27 ;;\n      esac\n      ;;\n    *)\n      echo \x27{{\"verdict\":\"ALLOW\",\"policy_triggered\":null,\"shadow_mode\":false,\"nsfw_overridable\":false}}\x27 ;;\n  esac\ndone\n",
            seen.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&mock_glide, fs::Permissions::from_mode(0o755)).unwrap();

    let pool = WorkerPool::new(WorkerConfig {
        glide_bin: mock_glide,
        glide_ep: "cpu".to_string(),
        glide_model_dir: None,
        glide_warm_file: None,
        idle_timeout: Duration::from_secs(10),
    });
    let svc = DaemonService::new(pool, tmp.path().to_path_buf(), None);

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

    let mut with_cut = page("https://lazada.com.ph/sale", "Lazada Online Shopping", "");
    with_cut.custom_rules = vec!["   ".to_string(), String::new(), "Block online shopping pages.".to_string()];
    with_cut.custom_rule_threshold = Some(0.25);
    assert_eq!(svc.evaluate_page(with_cut).await.verdict, "BLOCK");

    let sent: Vec<serde_json::Value> = fs::read_to_string(&seen)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(sent.len(), 3, "one batch call per page; the third page has other rules, so no cache hit");
    for req in &sent {
        let rules = req["rules"].as_array().expect("custom_rules batch");
        assert_eq!(rules.len(), 1, "blank rules are skipped: {req}");
        assert_eq!(rules[0]["rule"], "Block online shopping pages.");
    }
    for req in &sent[..2] {
        assert!(req["rules"][0].get("threshold").is_none(), "no caller cut means the glide default applies: {req}");
    }
    assert_eq!(sent[2]["rules"][0]["threshold"], serde_json::json!(0.25));
    assert_eq!(sent[0]["text"], "[Lazada Online Shopping | lazada.com.ph] This webpage is Lazada Online Shopping");
}
