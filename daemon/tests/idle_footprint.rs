#![cfg(any(target_os = "macos", target_os = "linux"))]
//! Runs only where the process memory can be read (macOS and Linux). A reading of 0 means the
//! reader failed, so it fails the test and can never pass without measuring.

use std::time::Duration;

use leko_daemon::workers::{process_phys_footprint_bytes, WorkerConfig, WorkerPool};

#[test]
fn daemon_idle_footprint_drops_below_20mb_with_zero_worker_ram() {
    let tmp = tempfile::tempdir().unwrap();
    let pool = WorkerPool::new(WorkerConfig {
        glide_bin: tmp.path().join("missing-glide"),
        glide_warm_file: None,
        idle_timeout: Duration::from_millis(50),
        ..WorkerConfig::default()
    });
    assert!(!pool.is_glide_running());
    assert_eq!(pool.warm_count(), 0, "nothing is warmed when no GLiDE warm file is set");
    let fp_bytes = process_phys_footprint_bytes();
    assert!(fp_bytes > 0, "the memory reading was 0, so nothing was measured");
    let fp_mb = fp_bytes as f64 / (1024.0 * 1024.0);
    println!("DAEMON_IDLE_FOOTPRINT_MB={fp_mb:.2}");
    assert!(fp_mb < 20.0, "expected idle footprint < 20 MB, got {fp_mb:.2} MB");
}
