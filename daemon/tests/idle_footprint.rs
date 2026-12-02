use std::time::Duration;

use leko_daemon::workers::{process_phys_footprint_bytes, WorkerConfig, WorkerPool};

#[test]
fn daemon_idle_footprint_drops_below_20mb_with_zero_worker_ram() {
    let tmp = tempfile::tempdir().unwrap();
    let pool = WorkerPool::new(WorkerConfig {
        glide_bin: tmp.path().join("missing-glide"),
        glide_warm_file: None,
        llama_bin: tmp.path().join("missing-llama"),
        llama_model: tmp.path().join("missing.gguf"),
        idle_timeout: Duration::from_millis(50),
        ..WorkerConfig::default()
    });
    assert!(!pool.is_glide_running());
    assert!(!pool.is_llama_running());
    let fp_mb = process_phys_footprint_bytes() as f64 / (1024.0 * 1024.0);
    assert!(fp_mb < 20.0, "expected idle footprint < 20 MB, got {fp_mb:.2} MB");
}
