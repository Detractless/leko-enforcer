//! Speaker isolation tests. This file holds the shared clip helpers and the worker life cycle and
//! failure tests; `parity.rs` holds the Python reference checks and `streaming.rs` the stream,
//! speed probe and gain gate checks.

mod parity;
mod streaming;

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use leko_voice::audio::{normalize_quiet_speech, read_wav_pcm};
use leko_voice::isolation::alkove_files::{models_dir, MODEL_FILES};
use leko_voice::isolation::worker_client::IsolationClient;
use sha2::{Digest, Sha256};

const ALKOVE_REV: &str = "75ea3e1f25fe81ed82a3202529fc458cdea0813a";

/// The 4 probe clips: the first 3 s of 01-short, then the 3 dictation fixtures.
pub const CLIPS: [&str; 4] = ["3s", "01-short", "02-medium", "03-long"];

/// Verdicts today's Python path gives on [`CLIPS`] with the user's voiceprint.
pub const EXPECTED_VERDICTS: [&str; 4] = ["MATCH", "MATCH", "MATCH", "REJECT"];

pub fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

/// The optimization plan folder, where probe results are written.
pub fn opt_dir() -> PathBuf {
    repo_root().join(".agent/opt/leko-enforcer/voice_isolation")
}

pub fn reference_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/isolation_worker/python_reference.json")
}

/// Where the live app keeps `voiceprint.json`.
pub fn support_dir() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join("Library/Application Support/Leko")
}

/// talk-venv Python, found the same way `isolation/oneshot.rs` finds it.
pub fn python_path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    std::env::var_os("LEKO_PTTS_PYTHON")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(home).join(".t3/scratch/phone-pilot/talk-venv/bin/python"))
}

/// Raw 16 kHz samples of one clip, before `normalize_quiet_speech`.
pub fn clip(name: &str) -> Vec<f32> {
    let file = if name == "3s" { "01-short" } else { name };
    let path = repo_root().join(format!("tests/fixtures/dictation-corpus/{file}.wav"));
    let (pcm, rate) = read_wav_pcm(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert_eq!(rate, 16_000, "{name} must be 16 kHz");
    if name == "3s" {
        pcm[..48_000].to_vec()
    } else {
        pcm
    }
}

/// A clip as `run_turn` hands it to isolation (normalized), plus the gain that was applied.
pub fn turn_input(name: &str) -> (Vec<f32>, f32) {
    let mut pcm = clip(name);
    let gain = normalize_quiet_speech(&mut pcm);
    (pcm, gain)
}

/// MATCH when isolation replaced the audio, REJECT when it refused the turn, FAIL_OPEN when it
/// let the turn through unchanged (no voiceprint, no Python, timeout or worker failure).
pub fn verdict_of(ok: bool, before: &[f32], after: &[f32]) -> &'static str {
    match (ok, before == after) {
        (false, _) => "REJECT",
        (true, false) => "MATCH",
        (true, true) => "FAIL_OPEN",
    }
}

/// Short commit id of the checkout, for the result files.
pub fn git_head() -> String {
    let out = Command::new("git").args(["-C", env!("CARGO_MANIFEST_DIR"), "rev-parse", "--short", "HEAD"]).output();
    out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}

/// Median and p95 (linear between ranks, as numpy does) of a list of times.
pub fn median_p95(times: &[f64]) -> (f64, f64) {
    let mut v = times.to_vec();
    v.sort_by(f64::total_cmp);
    let at = |q: f64| {
        let pos = q * (v.len() - 1) as f64;
        let (lo, hi) = (pos.floor() as usize, pos.ceil() as usize);
        v[lo] + (v[hi] - v[lo]) * (pos - lo as f64)
    };
    (at(0.5), at(0.95))
}

/// Round to 0.1 for the result files.
pub fn tenth(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}

/// The real `leko-voice` binary, which runs the worker with `--isolation-worker`.
pub fn worker_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_leko-voice"))
}

/// A client that starts the real binary and reads the live model folder.
pub fn native_client() -> IsolationClient {
    IsolationClient::default().with_worker_cmd(worker_bin()).with_models_dir(models_dir())
}

/// The 16-bit samples behind isolated audio (`i / 32768.0` is exact, so this undoes it).
pub fn as_i16(pcm: &[f32]) -> Vec<i16> {
    pcm.iter().map(|&x| (x * 32768.0) as i16).collect()
}

pub fn sha_i16(x: &[i16]) -> String {
    format!("{:x}", Sha256::digest(x.iter().flat_map(|s| s.to_le_bytes()).collect::<Vec<u8>>()))
}

pub fn sha_f32(x: &[f32]) -> String {
    format!("{:x}", Sha256::digest(x.iter().flat_map(|s| s.to_le_bytes()).collect::<Vec<u8>>()))
}

/// One turn must go on unisolated (true, audio unchanged) within the 10 s limit.
fn assert_fails_open(client: &IsolationClient, input: &[f32], dir: &Path, what: &str) {
    let mut turn = input.to_vec();
    let t = Instant::now();
    let ok = client.isolate(&mut turn, dir, None);
    assert!(ok && turn == input, "{what}: the turn must go on unisolated");
    assert!(t.elapsed() < Duration::from_secs(10), "{what}: took {:?}", t.elapsed());
}

#[test]
fn isolation_worker_failures_fail_open() {
    let input = turn_input("03-long").0;
    let bad_models = tempfile::tempdir().unwrap();
    for m in &MODEL_FILES {
        let mut bytes = fs::read(models_dir().join(m.file)).unwrap();
        if m.name == "focus" {
            bytes[1_000] ^= 0x55;
        }
        fs::write(bad_models.path().join(m.file), bytes).unwrap();
    }
    let client = native_client().with_models_dir(bad_models.path().to_path_buf());
    assert_fails_open(&client, &input, &support_dir(), "bad model hash");

    let bad_print = tempfile::tempdir().unwrap();
    fs::write(bad_print.path().join("voiceprint.json"), b"{not json").unwrap();
    let client = native_client();
    assert_fails_open(&client, &input, bad_print.path(), "bad voiceprint");
    assert_fails_open(&client, &input, bad_print.path(), "bad voiceprint again");
    assert_eq!(client.spawn_count(), 1, "a refused turn must not restart the worker");

    let client = Arc::new(native_client());
    let watcher = Arc::clone(&client);
    let killer = std::thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(10);
        while watcher.worker_pid().is_none() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(1));
        }
        let pid = watcher.worker_pid().expect("worker started").to_string();
        assert!(Command::new("kill").args(["-9", &pid]).status().unwrap().success());
        pid
    });
    assert_fails_open(&client, &input, &support_dir(), "worker killed mid-request");
    let pid = killer.join().unwrap();
    assert_eq!(client.worker_pid(), None);
    let alive = Command::new("kill").args(["-0", &pid]).stderr(Stdio::null()).status().unwrap().success();
    assert!(!alive, "killed worker {pid} was not reaped");
}

/// Start a worker, wait for its ready line, send `bytes`, close stdin; exit code, stdout, stderr.
fn feed_worker(bytes: &[u8]) -> (Option<i32>, String, String) {
    let print = support_dir().join("voiceprint.json");
    let mut child = Command::new(worker_bin())
        .args(["--isolation-worker", "--voiceprint"])
        .arg(print)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let mut ready = String::new();
    out.read_line(&mut ready).unwrap();
    assert!(ready.starts_with("READY protocol=1 "), "ready line: {ready}");
    let mut stdin = child.stdin.take().unwrap();
    let _ = stdin.write_all(bytes);
    drop(stdin);
    let (mut rest, mut err) = (String::new(), String::new());
    out.read_to_string(&mut rest).unwrap();
    child.stderr.take().unwrap().read_to_string(&mut err).unwrap();
    (child.wait().unwrap().code(), rest, err)
}

#[test]
fn isolation_worker_rejects_bad_request() {
    let bad_args: [&[&str]; 3] = [&["--bogus"], &[], &["--voiceprint"]];
    for args in bad_args {
        let out = Command::new(worker_bin()).arg("--isolation-worker").args(args).output().unwrap();
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(!out.stderr.is_empty() && out.stdout.is_empty(), "{args:?} must say why on stderr only");
    }
    let (code, out, err) = feed_worker(&(16_000u32 * 660 + 1).to_le_bytes());
    assert!(code == Some(1) && out.is_empty() && err.contains("over"), "oversize: {code:?} {out} {err}");
    let mut cut = 100u32.to_le_bytes().to_vec();
    cut.extend([0u8; 10]);
    let (code, out, err) = feed_worker(&cut);
    assert!(code == Some(1) && out.is_empty() && !err.is_empty(), "cut short: {code:?} {out} {err}");
    let (code, out, err) = feed_worker(&0u32.to_le_bytes());
    let want = "REJECT rms=0.00000 ratio=0.000 audio=0 compute_ms=0.0 reads=0\n";
    assert_eq!((code, out.as_str()), (Some(0), want), "empty request: {err}");
}

/// Run `kill_switch_child` in a fresh copy of this test binary; true when the fake Python ran.
fn python_ran(native: Option<&str>) -> bool {
    let tmp = tempfile::tempdir().unwrap();
    let (fake, marker) = (tmp.path().join("python"), tmp.path().join("python-ran"));
    fs::write(&fake, format!("#!/bin/sh\ntouch '{}'\necho 'REJECT rms=0.00000 ratio=0.000'\n", marker.display())).unwrap();
    fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
    let mut cmd = Command::new(std::env::current_exe().unwrap());
    cmd.args(["--exact", "kill_switch_child", "--ignored", "--nocapture"])
        .env("LEKO_PTTS_PYTHON", &fake)
        .env("LEKO_ISOLATION_WORKER_CMD", worker_bin())
        .env("KILL_SWITCH_SUPPORT", tmp.path());
    match native {
        Some(v) => cmd.env("LEKO_ISOLATION_NATIVE", v),
        None => cmd.env_remove("LEKO_ISOLATION_NATIVE"),
    };
    let out = cmd.output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success() && stdout.contains("1 passed"), "child run failed: {stdout}");
    marker.exists()
}

#[test]
#[ignore = "run by native_kill_switch_uses_python_oneshot in a child process"]
fn kill_switch_child() {
    let dir = PathBuf::from(std::env::var_os("KILL_SWITCH_SUPPORT").expect("KILL_SWITCH_SUPPORT"));
    fs::write(dir.join("voiceprint.json"), b"{}").unwrap();
    let mut pcm = vec![0.1f32; 16_000];
    let ok = leko_voice::isolation::isolate_and_verify_speaker(&mut pcm, &dir);
    println!("kill switch child: ok={ok}");
}

#[test]
fn native_kill_switch_uses_python_oneshot() {
    assert!(python_ran(Some("0")), "LEKO_ISOLATION_NATIVE=0 must send the turn to the Python script");
    assert!(!python_ran(None), "native isolation must never start Python");
}

fn cargo_tree(args: &[&str]) -> String {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
    let out = Command::new(cargo).current_dir(repo_root()).args(["tree", "--offline", "--prefix", "none"]).args(args).output();
    let out = out.expect("run cargo tree");
    assert!(out.status.success(), "cargo tree {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).to_string()
}

#[test]
fn alkove_dependency_is_pinned_and_minimal() {
    let manifest = fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml")).unwrap();
    let lines: Vec<&str> = manifest.lines().filter(|l| l.starts_with("alkove-")).collect();
    assert_eq!(lines.len(), 3, "{lines:?}");
    for l in lines {
        let pinned = l.contains(&format!("rev = \"{ALKOVE_REV}\""));
        assert!(pinned && !l.contains("branch") && !l.contains("tag") && !l.contains("features"), "{l}");
    }
    let lock = fs::read_to_string(repo_root().join("Cargo.lock")).unwrap();
    let source = format!("source = \"git+https://github.com/alkove-ai/alkove?rev={ALKOVE_REV}#{ALKOVE_REV}\"");
    assert_eq!(lock.matches(&source).count(), 3, "Cargo.lock must pin all 3 alkove crates");
    let users = cargo_tree(&["-p", "leko-voice", "-e", "normal", "-i", "alkove-engine"]);
    println!("cargo tree -p leko-voice -e normal -i alkove-engine:\n{users}");
    for line in users.lines().filter(|l| !l.is_empty()) {
        assert!(line.starts_with("alkove-") || line.starts_with("leko-voice "), "unexpected crate: {line}");
    }
    for krate in ["alkove-core", "alkove-engine", "alkove-native"] {
        for line in cargo_tree(&["-p", krate, "-e", "normal"]).lines().filter(|l| !l.is_empty()) {
            assert!(line.starts_with("alkove-"), "{krate} pulls a third-party crate: {line}");
        }
    }
    let features = cargo_tree(&["-p", "leko-voice", "-e", "features", "-i", "alkove-engine"]);
    assert!(!features.contains("\"fma\""), "the fma feature must stay off:\n{features}");
}
