use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use leko_glide::scoring::Scorer;
use leko_glide::ChoiceRequest;
use leko_voice::workers::{GlideWorker, KrokoSttWorker, SttBackend};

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
    let mut stt = KrokoSttWorker::default().with_worker_cmd(script.clone()).with_idle_timeout(Duration::ZERO);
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

fn food_question() -> ChoiceRequest {
    ChoiceRequest {
        state: "A recipe page about pasta.".into(),
        instructions: "Is this page about food?".into(),
        options: vec![("yes".into(), "About food".into()), ("no".into(), "Not about food".into())],
    }
}

#[test]
fn the_voice_glide_worker_starts_on_a_v3_only_folder_and_reports_a_failed_start() {
    println!("the voice glide worker starts on a v3 only folder and reports a failed start");
    let tmp = tempfile::tempdir().unwrap();
    let failing = tmp.path().join("failing-glide.sh");
    fs::write(&failing, "#!/bin/sh\necho 'error: missing model asset: /nowhere/glide-0.4b-fp16.glidem' >&2\nexit 1\n").unwrap();
    fs::set_permissions(&failing, fs::Permissions::from_mode(0o755)).unwrap();
    let worker = GlideWorker::new(failing, "cpu".into(), None, Duration::from_secs(30));
    let err = worker.score_choice(&food_question()).expect_err("a worker that cannot open its model fails the call");
    assert!(err.to_string().contains("voice log"), "the call says where the error went: {err}");
    let start = Instant::now();
    while !worker.worker_log().iter().any(|l| l.contains("error: missing model asset")) && start.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(worker.worker_log().iter().any(|l| l.contains("error: missing model asset")), "the error line reaches the voice log: {:?}", worker.worker_log());

    let Some(lab) = std::env::var_os("LEKO_GLIDE_Q8_GATES_DIR").filter(|v| !v.is_empty()) else {
        println!("NOT RUN: no GLiDE model folder");
        return;
    };
    let lab = PathBuf::from(lab).canonicalize().expect("the lab folder exists");
    let live = Path::new(&std::env::var("HOME").unwrap()).join("Library/Application Support/Leko/models");
    assert!(!lab.starts_with(live.canonicalize().unwrap_or(live)), "the lab folder is inside the live model folder; refusing to run");
    let dir = tmp.path().join("v3-only");
    fs::create_dir_all(&dir).unwrap();
    for name in ["tokenizer.json", "decision_config.json", "manifest.json"] {
        fs::copy(lab.join(name), dir.join(name)).unwrap_or_else(|e| panic!("the lab folder is missing {name}: {e}"));
    }
    let q8 = lab.join("self-contained/glide-0.4b-fp16.glidem-q8");
    assert!(q8.is_file(), "the lab folder is missing {}", q8.display());
    std::os::unix::fs::symlink(&q8, dir.join("glide-0.4b-fp16.glidem-q8")).unwrap();
    let bin = std::env::current_exe().unwrap().parent().and_then(|d| d.parent()).unwrap().join("glide-eval-cli");
    assert!(bin.is_file(), "build glide-eval-cli first: {} is missing", bin.display());
    let ep = if cfg!(all(target_os = "macos", target_arch = "aarch64")) { "metal" } else { "cpu" };
    let warm = leko_glide::model_file_to_open(&dir, leko_glide::ExecutionProvider::parse(ep).unwrap());
    assert_eq!(warm, dir.join("glide-0.4b-fp16.glidem-q8"), "warm-up reads the v3 file");
    // The worker finds its folder through LEKO_GLIDE_MSI_DIR, like the pill LaunchAgent sets it.
    std::env::set_var("LEKO_GLIDE_MSI_DIR", &dir);
    let worker = GlideWorker::new(bin, ep.into(), Some(warm), Duration::from_secs(30));
    let start = Instant::now();
    let res = worker.score_choice(&food_question());
    std::env::remove_var("LEKO_GLIDE_MSI_DIR");
    let res = res.unwrap_or_else(|e| panic!("the worker answers: {e}; log {:?}", worker.worker_log()));
    assert!(start.elapsed() < Duration::from_secs(12), "started and answered inside the 12 second limit: {:?}", start.elapsed());
    assert!(!res.predicted.is_empty(), "one choice answered");
    worker.stop();
}
