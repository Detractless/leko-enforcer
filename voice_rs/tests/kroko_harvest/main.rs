//! Gates for the sherpa to Kroko swap. `parity.rs` checks the transcripts, `idle.rs` the idle
//! timeouts. This file holds the pin, the stuck-decode and cancel limits, the bad model file
//! errors and the layout rules.

mod idle;
mod parity;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use leko_voice::workers::{KrokoSttWorker, SttBackend};

const KROKO_REV: &str = "218e57a48661bc826d8b972b6a22ad61b6024da5";
const KROKO_URL: &str = "https://github.com/Detractless/msi-kroko-stt";
const MODEL: &str = "kroko-asr-xl-en.krokom";

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn repo() -> PathBuf {
    crate_dir().parent().unwrap().to_path_buf()
}

fn git(args: &[&str]) -> String {
    let out = Command::new("git").current_dir(repo()).args(args).output().expect("run git");
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).to_string()
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn sherpa_is_gone_and_kroko_is_pinned() {
    println!("sherpa is gone and kroko is pinned");
    let manifest = fs::read_to_string(crate_dir().join("Cargo.toml")).unwrap();
    let line = manifest.lines().find(|l| l.starts_with("msi-kroko-stt")).expect("msi-kroko-stt in Cargo.toml");
    assert!(line.contains(&format!("git = \"{KROKO_URL}\"")) && line.contains(&format!("rev = \"{KROKO_REV}\"")), "{line}");
    assert!(!line.contains("branch") && !line.contains("tag"), "{line}");
    let lock = fs::read_to_string(repo().join("Cargo.lock")).unwrap();
    assert!(lock.contains(&format!("git+{KROKO_URL}?rev={KROKO_REV}#{KROKO_REV}")), "Cargo.lock does not pin the Kroko rev");

    for gone in ["src/dictation/sherpa_ffi.rs", "src/dictation/oneshot.rs"] {
        assert!(!crate_dir().join(gone).exists(), "{gone} must be deleted");
    }
    let banned = ["sherpa", "LEKO_SHERPA_C_API", "sherpa-onnx-offline"];
    let mut files = Vec::new();
    rust_files(&crate_dir().join("src"), &mut files);
    for file in &files {
        let text = fs::read_to_string(file).unwrap().to_lowercase();
        for word in banned {
            assert!(!text.contains(&word.to_lowercase()), "{} still mentions {word}", file.display());
        }
    }
    let workflow = fs::read_to_string(repo().join(".github/workflows/dictation-benchmark.yml")).unwrap();
    assert!(!workflow.to_lowercase().contains("sherpa"), "the benchmark workflow still installs sherpa");
}

/// Mock worker that says ready and then never answers a request.
fn stuck_worker(dir: &Path) -> PathBuf {
    let script = dir.join("stuck-stt.sh");
    let body = "#!/bin/sh\necho '{\"ready\":true,\"load_ms\":1,\"version\":\"mock\",\"protocol\":1}'\nexec sleep 6017\n";
    fs::write(&script, body).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    script
}

#[test]
fn a_stuck_decode_times_out_and_a_cancel_returns_quickly() {
    println!("a stuck decode times out and a cancel returns quickly");
    let tmp = tempfile::tempdir().unwrap();
    let mut stt = KrokoSttWorker::default().with_worker_cmd(stuck_worker(tmp.path()));
    stt.kroko_model_dir = tmp.path().to_path_buf();
    let stt = Arc::new(stt);

    // A cancel during the stuck decode returns well inside a second and leaves no worker.
    let cancel = Arc::new(AtomicBool::new(false));
    let (worker, flag) = (Arc::clone(&stt), Arc::clone(&cancel));
    let run = std::thread::spawn(move || worker.transcribe_primary_cancellable(&[0.1; 1600], &flag));
    std::thread::sleep(Duration::from_millis(500));
    assert!(stt.is_loaded(), "the stuck worker is running");
    let alive = || Command::new("pgrep").args(["-f", "sleep 6017"]).output().unwrap().status.success();
    assert!(alive(), "the stuck worker process must exist");
    let asked = Instant::now();
    cancel.store(true, Ordering::SeqCst);
    let result = run.join().unwrap();
    let took = asked.elapsed();
    assert!(result.is_err() && took < Duration::from_secs(1), "cancel took {took:?}: {result:?}");
    assert!(!stt.is_loaded(), "the cancelled worker must be gone");
    assert!(!alive(), "the cancelled worker process is still alive");

    // Without a cancel the decode ends at the 15 s limit with a plain timeout, not a hang or a retry.
    let started = Instant::now();
    let err = stt.transcribe_primary(&[0.1; 1600]).expect_err("a stuck decode must fail");
    let took = started.elapsed();
    assert!(err.contains("timed out"), "plain timeout message expected: {err}");
    assert!(took >= Duration::from_secs(14) && took < Duration::from_secs(20), "timeout after {took:?}");
    assert!(!stt.is_loaded(), "the timed-out worker must be gone");
    println!("cancel returned in {:?}; the stuck decode timed out after {took:?}: {err}", asked.elapsed());
}

/// The folder with the real model, found the way the app and the parity test find it:
/// `LEKO_KROKO_MODEL_DIR` when set, else the app's own models folder. It is only read here.
fn real_model_dir() -> PathBuf {
    let dir = KrokoSttWorker::default().kroko_model_dir;
    assert!(dir.join(MODEL).is_file(), "no {MODEL} in {} (set LEKO_KROKO_MODEL_DIR)", dir.display());
    dir
}

/// Names of the entries in a folder plus the length, bytes and mtime of each file, for a before and after compare.
fn snapshot(dir: &Path) -> Vec<(String, u64, Vec<u8>, std::time::SystemTime)> {
    let mut rows: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| {
            let m = e.metadata().unwrap();
            (e.file_name().to_string_lossy().to_string(), m.len(), fs::read(e.path()).unwrap_or_default(), m.modified().unwrap())
        })
        .collect();
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    rows
}

#[test]
fn a_missing_or_broken_krokom_file_gives_a_plain_error_and_writes_nothing() {
    println!("a missing or broken krokom file gives a plain error and writes nothing");
    std::env::set_var("LEKO_STT_WORKER_CMD", env!("CARGO_BIN_EXE_leko-voice"));
    let real = real_model_dir().join(MODEL);
    let real_before = fs::metadata(&real).map(|m| (m.len(), m.modified().unwrap())).unwrap();

    let tmp = tempfile::tempdir().unwrap();
    let cases: [(&str, Option<Vec<u8>>); 4] = [
        ("missing", None),
        ("empty", Some(Vec::new())),
        ("truncated", Some(fs::read(&real).map(|b| b[..1 << 20].to_vec()).unwrap())),
        ("garbage", Some(b"this is not a kroko model file at all, just text".repeat(4000))),
    ];
    for (what, bytes) in cases {
        let dir = tmp.path().join(what);
        fs::create_dir_all(&dir).unwrap();
        if let Some(bytes) = &bytes {
            fs::write(dir.join(MODEL), bytes).unwrap();
        }
        let before = snapshot(&dir);
        let mut stt = KrokoSttWorker::default();
        stt.kroko_model_dir = dir.clone();
        let err = stt.transcribe_primary(&[0.1; 16_000]).expect_err(what);
        println!("{what}: {err}");
        assert!(err.contains(MODEL) && err.contains("LEKO_KROKO_MODEL_DIR"), "{what}: the error must name the file and the setting: {err}");
        assert!(!err.contains("panicked") && !err.contains("RUST_BACKTRACE"), "{what}: plain words expected: {err}");
        assert!(!stt.is_loaded(), "{what}: no worker may be left");
        assert!(snapshot(&dir) == before, "{what}: the model folder was written to");
    }
    let real_after = fs::metadata(&real).map(|m| (m.len(), m.modified().unwrap())).unwrap();
    assert_eq!(real_before, real_after, "the real model file changed");
}

#[test]
fn kroko_files_keep_the_layout_rules_and_no_model_is_tracked() {
    println!("kroko files keep the layout rules and no model is tracked");
    let new_names = ["voice_rs/src/dictation/idle_settings.rs", "voice_rs/src/dictation/kroko_model_file.rs"];
    let mut files: Vec<String> = new_names.iter().map(|s| s.to_string()).collect();
    // The Rust files the Kroko swap (140953e) added or changed, plus any new local file.
    for line in git(&["diff", "--name-only", "--diff-filter=AM", "140953e^", "140953e", "--"]).lines().chain(git(&["ls-files", "--others", "--exclude-standard"]).lines()) {
        if line.ends_with(".rs") && repo().join(line).is_file() && !files.iter().any(|f| f == line) {
            files.push(line.to_string());
        }
    }
    assert!(files.len() >= 10, "expected the changed Rust files, found {files:?}");
    let (em, en) = ('\u{2014}', '\u{2013}');
    for f in &files {
        let text = fs::read_to_string(repo().join(f)).unwrap_or_else(|e| panic!("{f}: {e}"));
        assert!(text.lines().count() < 350, "{f} has {} lines", text.lines().count());
        assert!(!text.contains(em) && !text.contains(en), "{f} has an em or en dash");
    }
    for f in new_names.iter().map(|s| s.to_string()).chain(["voice_rs/tests/kroko_harvest/main.rs".into(), "voice_rs/tests/kroko_harvest/parity.rs".into(), "voice_rs/tests/kroko_harvest/idle.rs".into()]) {
        let stem = Path::new(&f).file_stem().unwrap().to_str().unwrap();
        assert!(stem.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'), "{f} is not snake_case");
        for catch_all in ["utils", "helpers", "misc", "common", "shared", "manager", "temp", "new", "old", "final", "copy", "v2"] {
            assert!(!stem.split('_').any(|w| w == catch_all), "{f} uses the catch-all word {catch_all}");
        }
    }
    for dir in ["voice_rs/src/dictation", "voice_rs/tests/kroko_harvest"] {
        let count = fs::read_dir(repo().join(dir)).unwrap().flatten().filter(|e| e.path().is_file()).count();
        assert!(count <= 8, "{dir} holds {count} files");
    }
    let tracked = git(&["ls-files", "--cached", "--others", "--exclude-standard"]);
    for line in tracked.lines() {
        let model = [".krokom", ".onnx", ".wav"].iter().any(|e| line.ends_with(e));
        assert!(!model || line.starts_with("tests/fixtures/dictation-corpus/"), "model or audio file tracked: {line}");
    }
}
