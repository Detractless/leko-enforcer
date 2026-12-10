//! Idle unload checks: the two defaults, the overrides, and that a busy worker is never unloaded.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;
use std::time::{Duration, Instant};

use leko_voice::dictation::idle_settings::{isolation_idle_timeout, speech_idle_timeout};
use leko_voice::workers::{KrokoSttWorker, SttBackend};

const SPEECH: &str = "LEKO_STT_IDLE_UNLOAD_SECONDS";
const ISOLATION: &str = "LEKO_ISOLATION_IDLE_UNLOAD_SECONDS";

fn secs(d: Duration) -> u64 {
    d.as_secs()
}

#[test]
fn speech_unloads_after_fifteen_idle_seconds_and_isolation_keeps_three_hundred() {
    let name = "speech unloads after fifteen idle seconds and isolation keeps three hundred";
    println!("{name}");
    std::env::remove_var(SPEECH);
    std::env::remove_var(ISOLATION);
    assert_eq!((secs(speech_idle_timeout()), secs(isolation_idle_timeout())), (15, 300), "defaults");

    // Each setting moves only its own worker.
    std::env::set_var(SPEECH, "40");
    assert_eq!((secs(speech_idle_timeout()), secs(isolation_idle_timeout())), (40, 300), "speech override");
    std::env::remove_var(SPEECH);
    std::env::set_var(ISOLATION, "600");
    assert_eq!((secs(speech_idle_timeout()), secs(isolation_idle_timeout())), (15, 600), "isolation override");

    // Zero means never unload; empty or text falls back to the default.
    std::env::set_var(ISOLATION, "0");
    assert_eq!(secs(isolation_idle_timeout()), 0);
    for bad in ["", "soon", "-5", "1.5"] {
        std::env::set_var(SPEECH, bad);
        std::env::set_var(ISOLATION, bad);
        assert_eq!((secs(speech_idle_timeout()), secs(isolation_idle_timeout())), (15, 300), "value {bad:?}");
    }
    std::env::remove_var(SPEECH);
    std::env::remove_var(ISOLATION);

    // The worker built with no override really starts with the 15 s speech timeout.
    let worker = KrokoSttWorker::default();
    assert!(!worker.maybe_unload_if_idle() && !worker.is_loaded());
}

/// Mock worker whose decode takes `decode` seconds.
fn slow_worker(dir: &std::path::Path, decode: &str) -> std::path::PathBuf {
    let script = dir.join("slow-stt.sh");
    let body = format!(
        "#!/bin/sh\necho '{{\"ready\":true,\"load_ms\":1,\"version\":\"mock\",\"protocol\":1}}'\nwhile :; do\n  n=$(dd bs=65536 count=1 2>/dev/null | wc -c)\n  [ \"$n\" -gt 0 ] || exit 0\n  sleep {decode}\n  echo '{{\"text\":\"slow text\",\"decode_ms\":1}}'\ndone\n"
    );
    fs::write(&script, body).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    script
}

#[test]
fn an_idle_unload_never_stops_a_running_decode() {
    println!("an idle unload never stops a running decode");
    let tmp = tempfile::tempdir().unwrap();
    let script = slow_worker(tmp.path(), "1.5");
    let mut stt = KrokoSttWorker::default().with_worker_cmd(script).with_idle_timeout(Duration::from_millis(50));
    stt.kroko_model_dir = tmp.path().to_path_buf();
    let stt = Arc::new(stt);

    let decoder = Arc::clone(&stt);
    let started = Instant::now();
    let decode = std::thread::spawn(move || decoder.transcribe_primary(&[0.1; 1600]));
    // Poll the way the UI loop does for the whole decode, 20 times longer than the idle timeout.
    let mut polls = 0;
    while !decode.is_finished() {
        assert!(!stt.maybe_unload_if_idle(), "the idle unload fired during a running decode (poll {polls})");
        polls += 1;
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(started.elapsed() > Duration::from_millis(1000), "the decode was not slow enough to test anything");
    assert_eq!(decode.join().unwrap().expect("decode"), "slow text");
    assert_eq!(stt.idle_unloads(), 0, "no unload while busy ({polls} polls)");
    assert!(stt.is_loaded(), "the worker is kept after the decode");

    // Once the decode is over and the timeout passes, the unload does happen.
    let deadline = Instant::now() + Duration::from_secs(3);
    while !stt.maybe_unload_if_idle() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!((stt.idle_unloads(), stt.is_loaded()), (1, false), "idle unload after the decode");
}
