use std::time::Duration;

use leko_glide::{
    process_phys_footprint_bytes, resolve_model_dir, warm_model_file, ChoiceRequest,
    ExecutionProvider, GlideConfig, GlideEngine, Scorer,
};

#[test]
fn idle_unload_frees_session_and_triggers_page_cache_prewarm() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let dummy_path = tmp.path().join("dummy.bin");
    std::fs::write(&dummy_path, vec![7u8; 2 * 1024 * 1024 + 13]).expect("write dummy");
    let warmed = warm_model_file(dummy_path)
        .join()
        .expect("join warm thread")
        .expect("warm result");
    assert_eq!(warmed, (2 * 1024 * 1024 + 13) as u64);

    let model_dir = resolve_model_dir(None).expect("resolve dir");
    if !model_dir.join("manifest.json").is_file() {
        return;
    }

    let baseline_bytes = process_phys_footprint_bytes();
    let engine = GlideEngine::open(GlideConfig {
        model_dir: Some(model_dir),
        model_filename: None,
        execution_provider: ExecutionProvider::Cpu,
        idle_timeout: Some(Duration::from_millis(150)),
        keep_model_warm: true,
        verify_sha256: true,
        intra_threads: 4,
    })
    .expect("open engine");

    let initial_warms = engine.warm_count();
    assert!(initial_warms >= 1);
    assert!(!engine.is_loaded());

    let res = engine
        .score_choice(&ChoiceRequest {
            state: "block instagram for two hours".to_string(),
            instructions: "Which broad outcome best matches the user's request?".to_string(),
            options: vec![
                ("change_state".to_string(), "Change rules".to_string()),
                ("inspect_state".to_string(), "Inspect rules".to_string()),
            ],
        })
        .expect("score choice");
    assert_eq!(res.predicted, "change_state");
    assert!(engine.is_loaded());
    let active_bytes = process_phys_footprint_bytes();
    assert!(
        active_bytes > baseline_bytes,
        "expected active footprint ({active_bytes}) > baseline ({baseline_bytes})"
    );

    std::thread::sleep(Duration::from_millis(320));
    assert!(!engine.is_loaded(), "expected idle reaper to unload session");
    assert!(engine.unload_count() >= 1);
    assert!(engine.warm_count() > initial_warms);

    let idle_bytes = process_phys_footprint_bytes();
    if baseline_bytes > 0 {
        let delta_mb = idle_bytes.saturating_sub(baseline_bytes) as f64 / (1024.0 * 1024.0);
        let active_delta_mb = active_bytes.saturating_sub(baseline_bytes) as f64 / (1024.0 * 1024.0);
        assert!(
            idle_bytes < active_bytes || delta_mb < 80.0,
            "expected footprint drop after unload: baseline={baseline_bytes} active={active_bytes} ({active_delta_mb:.1} MB) idle={idle_bytes} ({delta_mb:.1} MB)"
        );
    }
}
