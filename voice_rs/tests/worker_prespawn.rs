use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use leko_glide::scoring::Scorer;
use leko_glide::ChoiceRequest;
use leko_voice::workers::{GlideWorker, SherpaOnnxSttWorker, SttBackend};

#[test]
fn ptt_start_prespawns_glide_and_idle_unloads_with_prewarm() {
    let tmp = tempfile::tempdir().unwrap();
    let mock_glide = tmp.path().join("mock-glide.sh");
    fs::write(
        &mock_glide,
        "#!/bin/sh\nwhile IFS= read -r line; do\n  echo '{\"predicted\":\"change_state\",\"probabilities\":{\"change_state\":0.9,\"inspect_state\":0.1},\"margin\":0.8,\"latency_ms\":1.0}'\ndone\n",
    )
    .unwrap();
    fs::set_permissions(&mock_glide, fs::Permissions::from_mode(0o755)).unwrap();

    let warm = tmp.path().join("model_fp16.onnx");
    fs::write(&warm, vec![3u8; 2 * 1024 * 1024]).unwrap();

    let worker = GlideWorker::new(mock_glide, "cpu".into(), Some(warm), Duration::from_millis(200));
    assert!(worker.warm_count() >= 1);
    assert!(!worker.is_running());

    worker.prespawn_on_ptt_start();
    std::thread::sleep(Duration::from_millis(120));
    assert!(worker.is_running());

    let res = worker
        .score_choice(&ChoiceRequest {
            state: "block youtube".into(),
            instructions: "Intent?".into(),
            options: vec![
                ("change_state".into(), "Change".into()),
                ("inspect_state".into(), "Inspect".into()),
            ],
        })
        .unwrap();
    assert_eq!(res.predicted, "change_state");

    worker.stop();
    assert!(!worker.is_running());
    assert!(worker.exit_count() >= 1);
    assert!(worker.warm_count() >= 2);
}

/// Mock `--stt-worker`: logs each spawn to `<script>.spawns`, waits `ready` s before its ready line,
/// then answers each request with "mock text" after `decode` s. Returns (script, model dir).
fn mock_stt(dir: &Path, ready: &str, decode: &str) -> (PathBuf, PathBuf) {
    let model = dir.join("model");
    fs::create_dir_all(&model).unwrap();
    fs::write(model.join("tokens.txt"), "").unwrap();
    fs::write(model.join("encoder.onnx"), "").unwrap();
    let script = dir.join("mock-stt.sh");
    let body = format!(
        "#!/bin/sh\necho spawn >> \"$0.spawns\"\nsleep {ready}\necho '{{\"ready\":true,\"load_ms\":1,\"version\":\"mock\",\"protocol\":1}}'\nwhile :; do\n  n=$(dd bs=65536 count=1 2>/dev/null | wc -c)\n  [ \"$n\" -gt 0 ] || exit 0\n  sleep {decode}\n  echo '{{\"text\":\"mock text\",\"decode_ms\":1}}'\ndone\n"
    );
    fs::write(&script, body).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    (script, model)
}

fn spawn_count(script: &Path) -> usize {
    fs::read_to_string(format!("{}.spawns", script.display())).map(|s| s.lines().count()).unwrap_or(0)
}

#[test]
fn ptt_start_prespawns_stt_worker_once() {
    let tmp = tempfile::tempdir().unwrap();
    let (script, model) = mock_stt(tmp.path(), "0.3", "0");
    let mut stt = SherpaOnnxSttWorker::default().with_worker_cmd(script.clone()).with_idle_timeout(Duration::ZERO);
    stt.kroko_model_dir = model;
    let stt = Arc::new(stt);
    assert!(!stt.is_loaded());

    stt.prespawn_on_ptt_start();
    std::thread::sleep(Duration::from_millis(50));
    assert!(stt.is_loaded(), "prespawn holds the slot while the worker starts");
    let t0 = Instant::now();
    let text = stt.transcribe_primary(&[0.1; 160]).expect("request during prespawn");
    assert_eq!(text, "mock text");
    assert!(t0.elapsed() < Duration::from_millis(1500), "the request waited too long");
    assert_eq!(spawn_count(&script), 1, "a request before the ready line must not spawn a second worker");

    stt.prespawn_on_ptt_start();
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(stt.transcribe_primary(&[0.1; 160]).unwrap(), "mock text");
    assert_eq!(spawn_count(&script), 1, "no new spawn while a worker is loaded");
    stt.unload();
    assert!(!stt.is_loaded());
}
