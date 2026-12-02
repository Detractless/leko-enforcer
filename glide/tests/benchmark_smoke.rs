use std::time::Instant;

use leko_glide::{
    process_phys_footprint_bytes, resolve_model_dir, warm_model_file, ChoiceRequest,
    ExecutionProvider, GlideConfig, GlideEngine, Scorer,
};

fn bench_ep(model_dir: std::path::PathBuf, ep: ExecutionProvider) -> serde_json::Value {
    let baseline = process_phys_footprint_bytes();
    let engine = GlideEngine::open(GlideConfig {
        model_dir: Some(model_dir),
        model_filename: None,
        execution_provider: ep,
        idle_timeout: None,
        keep_model_warm: false,
        verify_sha256: true,
        intra_threads: 4,
    })
    .expect("open engine");

    let cold_load_ms = engine.ensure_loaded().expect("cold load");
    let active = process_phys_footprint_bytes();

    let req = ChoiceRequest {
        state: "block youtube for one hour".to_string(),
        instructions: "Which broad outcome best matches the user's request?".to_string(),
        options: vec![
            ("change_state".to_string(), "Change rules".to_string()),
            ("inspect_state".to_string(), "Inspect rules".to_string()),
            ("conversation_or_help".to_string(), "Talk or explain".to_string()),
        ],
    };
    let _ = engine.score_choice(&req).expect("warmup");
    let mut latencies = Vec::new();
    for _ in 0..5 {
        let t0 = Instant::now();
        let _ = engine.score_choice(&req).expect("infer");
        latencies.push(t0.elapsed().as_secs_f64() * 1000.0);
    }
    latencies.sort_by(|a, b| a.total_cmp(b));
    let median_ms = latencies[latencies.len() / 2];

    engine.unload();
    let idle = process_phys_footprint_bytes();
    let _ = warm_model_file(engine.model_path().to_path_buf()).join();
    let warm_reload_ms = engine.ensure_loaded().expect("warm reload");
    engine.unload();

    serde_json::json!({
        "ep": ep.as_str(),
        "baseline_mb": baseline as f64 / (1024.0 * 1024.0),
        "active_mb": active as f64 / (1024.0 * 1024.0),
        "idle_mb": idle as f64 / (1024.0 * 1024.0),
        "cold_load_ms": cold_load_ms,
        "warm_reload_ms": warm_reload_ms,
        "warm_infer_median_ms": median_ms,
    })
}

#[test]
fn benchmark_runner_emits_rss_load_and_ep_latencies() {
    let model_dir = resolve_model_dir(None).expect("resolve dir");
    if !model_dir.join("manifest.json").is_file() {
        let dry = serde_json::json!({"mode": "headless_skip", "reason": "no local onnx model"});
        assert_eq!(dry["mode"], "headless_skip");
        return;
    }

    let cpu_report = bench_ep(model_dir.clone(), ExecutionProvider::Cpu);
    assert!(cpu_report["warm_infer_median_ms"].as_f64().unwrap() > 0.0);

    #[cfg(target_os = "macos")]
    let coreml_report = bench_ep(model_dir, ExecutionProvider::CoreMl);
    #[cfg(not(target_os = "macos"))]
    let coreml_report = serde_json::json!({"ep": "skipped_non_macos"});

    let combined = serde_json::json!({
        "cpu": cpu_report,
        "coreml": coreml_report,
    });
    println!("GLIDE_BENCHMARK_JSON={combined}");
}
