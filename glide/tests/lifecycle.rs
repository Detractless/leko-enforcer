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

/// Contract x86-parity-bench-baseline AC-003: `glide-cpu-bench manifest` writes a manifest the
/// loader accepts with the sha256 check on. Needs no real model, so it runs on every OS.
#[test]
fn cpu_bench_manifest_is_accepted_by_the_model_loader_with_sha_check() {
    use std::process::Command;
    let bin = env!("CARGO_BIN_EXE_glide-cpu-bench");
    let run = |dir: &std::path::Path| {
        Command::new(bin).args(["manifest", "--model-dir", dir.to_str().unwrap()]).output().expect("run manifest")
    };
    let tmp = tempfile::tempdir().expect("tempdir");
    let dir = tmp.path().join("model");
    std::fs::create_dir_all(&dir).unwrap();
    let cfg = r#"{"format_version":1,"backbone":"modernbert","pooling":"last","max_len":8192,"trunc_head":256,"temperature":1.0,"model_name":"glide-0.4b","codes":["A","B"]}"#;
    std::fs::write(dir.join("decision_config.json"), cfg).unwrap();
    std::fs::write(dir.join("glide-0.4b-fp16.glidem"), vec![3u8; 4099]).unwrap();

    // The tokenizer is missing: the command fails and writes nothing.
    let missing = run(&dir);
    assert!(!missing.status.success() && missing.stdout.is_empty());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("tokenizer.json"));
    assert!(!dir.join("manifest.json").exists(), "a failed run must not leave a manifest");
    assert!(!run(&tmp.path().join("no-such-folder")).status.success());

    std::fs::write(dir.join("tokenizer.json"), "{\"version\":\"1.0\"}").unwrap();
    let first = run(&dir);
    assert!(first.status.success(), "stderr: {}", String::from_utf8_lossy(&first.stderr));
    assert!(String::from_utf8_lossy(&first.stdout).contains("\"result\":\"written\""));
    let written = std::fs::read(dir.join("manifest.json")).unwrap();
    let (manifest, _, tok_path, model_path) = leko_glide::validate_model_dir(&dir, None, true).expect("loader accepts it");
    assert_eq!(manifest.selected_variant.as_deref(), Some("msi_fp16"));
    assert_eq!(manifest.files.len(), 3);
    assert!(manifest.files.keys().all(|k| !k.contains('/') && !k.contains('\\')), "keys must be bare file names");
    assert_eq!(manifest.files["glide-0.4b-fp16.glidem"].bytes, 4099);
    assert_eq!(tok_path, dir.join("tokenizer.json"));
    assert_eq!(model_path, dir.join("glide-0.4b-fp16.glidem"));

    // A second run gives the same file, byte for byte.
    let second = run(&dir);
    assert!(second.status.success() && String::from_utf8_lossy(&second.stdout).contains("\"result\":\"unchanged\""));
    assert_eq!(std::fs::read(dir.join("manifest.json")).unwrap(), written);

    // The hashes are real: one changed byte in the weights makes the loader refuse the folder.
    let mut weights = vec![3u8; 4099];
    weights[100] = 4;
    std::fs::write(dir.join("glide-0.4b-fp16.glidem"), weights).unwrap();
    assert!(leko_glide::validate_model_dir(&dir, None, true).is_err(), "sha256 check must catch a changed file");
}
