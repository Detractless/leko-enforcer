//! Speaker isolation tests. This file holds the worker life cycle, idle and failure tests;
//! `clip_fixtures.rs` the shared clip helpers, `parity.rs` the Python reference checks and
//! `streaming.rs` the stream, speed probe and gain gate checks, with `stream_fixtures.rs` and
//! `turn_timing.rs` holding their stream and timing helpers.

mod clip_fixtures;
mod parity;
mod stream_fixtures;
mod streaming;
mod turn_timing;

pub use clip_fixtures::*;

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use leko_voice::isolation::alkove_files::{models_dir, MODEL_FILES};
use leko_voice::isolation::worker_client::IsolationClient;

const ALKOVE_REV: &str = "9eeb44b19178733df361af5f0e3f9e052dcc8137";
const ALKOVE_URL: &str = "https://github.com/Detractless/alkove";

/// One turn must go on unisolated (true, audio within `tol` of the input) within the 10 s limit.
/// A failed worker leaves the audio untouched (`tol` 0); a worker that runs without a usable
/// print passes the turn through ungated, only rounded to 16 bits on the way (D8).
fn assert_fails_open(client: &IsolationClient, input: &[f32], dir: &Path, what: &str, tol: f32) {
    let mut turn = input.to_vec();
    let t = Instant::now();
    let ok = client.isolate(&mut turn, dir, None);
    let same = turn.len() == input.len() && turn.iter().zip(input).all(|(a, b)| (a - b).abs() <= tol);
    let worst = turn.iter().zip(input).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
    assert!(ok && same, "{what}: the turn must go on unisolated (ok={ok}, worst gap {worst:e}, {} vs {} samples): {}", turn.len(), input.len(), client.last_reply());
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
    assert_fails_open(&client, &input, &support_dir(), "bad model hash", 0.0);

    let bad_print = tempfile::tempdir().unwrap();
    fs::write(bad_print.path().join("voiceprint.json"), b"{not json").unwrap();
    let client = native_client();
    let rounding = 2.0 / 32_768.0; // two 16-bit steps: the worker's i16 round trip
    assert_fails_open(&client, &input, bad_print.path(), "bad voiceprint", rounding);
    assert_fails_open(&client, &input, bad_print.path(), "bad voiceprint again", rounding);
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
    assert_fails_open(&client, &input, &support_dir(), "worker killed mid-request", 0.0);
    let pid = killer.join().unwrap();
    assert_eq!(client.worker_pid(), None);
    let alive = Command::new("kill").args(["-0", &pid]).stderr(Stdio::null()).status().unwrap().success();
    assert!(!alive, "killed worker {pid} was not reaped");
}

/// A mock isolation worker (sh) that logs each spawn to `<script>.spawns`, prints its ready line
/// after `ready` seconds and answers every request with a protocol 2 REJECT after `turn` seconds;
/// a model folder with 3 files of the right sizes; a support folder with a `voiceprint.json`.
fn mock_isolation(dir: &Path, ready: &str, turn: &str) -> (PathBuf, PathBuf, PathBuf) {
    let script = dir.join("mock-isolation.sh");
    let body = format!(
        "#!/bin/sh\necho spawn >> \"$0.spawns\"\nsleep {ready}\necho 'READY protocol=2 load_ms=0.0 hash_ms=0.0'\nwhile :; do\n  n=$(dd bs=65536 count=1 2>/dev/null | wc -c)\n  [ \"$n\" -gt 0 ] || exit 0\n  sleep {turn}\n  echo 'REJECT gate=other score=0.100 turn=4000 mode=none ratio=0.000 audio=0 release_ms=0.0 split_ms=0.0 compute_ms=0.0 rebuilds=0'\ndone\n"
    );
    fs::write(&script, body).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    let models = dir.join("models");
    fs::create_dir_all(&models).unwrap();
    for m in &MODEL_FILES {
        fs::File::create(models.join(m.file)).unwrap().set_len(m.bytes).unwrap();
    }
    let support = dir.join("support");
    fs::create_dir_all(&support).unwrap();
    fs::write(support.join("voiceprint.json"), b"{}").unwrap();
    (script, models, support)
}

fn mock_spawns(script: &Path) -> usize {
    fs::read_to_string(format!("{}.spawns", script.display())).map(|s| s.lines().count()).unwrap_or(0)
}

fn pid_alive(pid: u32) -> bool {
    Command::new("kill").args(["-0", &pid.to_string()]).stderr(Stdio::null()).status().unwrap().success()
}

#[test]
fn ptt_start_prespawns_isolation_worker_once() {
    let tmp = tempfile::tempdir().unwrap();
    let (script, models, support) = mock_isolation(tmp.path(), "0.3", "0");
    let base = || IsolationClient::default().with_worker_cmd(script.clone()).with_idle_timeout(Duration::ZERO);
    let no_models = Arc::new(base().with_models_dir(tmp.path().join("missing")));
    no_models.prespawn_on_ptt_start(&support);
    let client = Arc::new(base().with_models_dir(models));
    client.prespawn_on_ptt_start(&tmp.path().join("no-such-folder"));
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(mock_spawns(&script), 0, "no prespawn without a model file or a support folder");
    assert!(!client.is_loaded());

    client.prespawn_on_ptt_start(&support);
    std::thread::sleep(Duration::from_millis(50));
    assert!(client.is_loaded(), "prespawn holds the slot while the worker starts");
    client.prespawn_on_ptt_start(&support);
    let mut pcm = vec![0.1f32; 4_000];
    let t0 = Instant::now();
    let ok = client.isolate(&mut pcm, &support, None);
    let waited = t0.elapsed();
    assert!(!ok, "the request must get the worker's REJECT, not fail open: {}", client.last_reply());
    assert!(waited >= Duration::from_millis(150) && waited < Duration::from_secs(2), "waited {waited:?} for the ready line");
    assert_eq!((mock_spawns(&script), client.spawn_count()), (1, 1), "exactly one spawn");
    assert!(client.worker_pid().is_some_and(pid_alive), "the prespawned worker stays warm");
}

#[test]
fn isolation_idle_unload_never_kills_inflight_request() {
    let tmp = tempfile::tempdir().unwrap();
    let (script, models, support) = mock_isolation(tmp.path(), "0", "0.3");
    let client = Arc::new(IsolationClient::default().with_worker_cmd(script.clone()).with_models_dir(models).with_idle_timeout(Duration::from_millis(50)));
    let turn = Arc::clone(&client);
    let dir = support.clone();
    let inflight = std::thread::spawn(move || turn.isolate(&mut vec![0.1f32; 4_000], &dir, None));
    while !inflight.is_finished() {
        assert!(!client.maybe_unload_if_idle(), "the reaper killed a request in flight");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!client.maybe_unload_if_idle(), "idle time starts when the request ends");
    assert!(!inflight.join().unwrap(), "the request must get the worker's REJECT: {}", client.last_reply());
    assert_eq!(client.idle_unloads(), 0);
    let pid = client.worker_pid().expect("worker stays loaded after the request");
    let deadline = Instant::now() + Duration::from_secs(2);
    while !client.maybe_unload_if_idle() {
        assert!(Instant::now() < deadline, "the idle worker was never unloaded");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!((client.idle_unloads(), client.worker_pid(), client.is_loaded()), (1, None, false));
    assert!(!pid_alive(pid), "idle worker {pid} was not killed and reaped");
    assert!(!client.isolate(&mut vec![0.1f32; 4_000], &support, None), "the next turn respawns the worker");
    assert_eq!(mock_spawns(&script), 2);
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
    assert!(ready.starts_with("READY protocol=2 "), "ready line: {ready}");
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
    // An empty turn is shorter than the timbre minimum, so it takes the short-turn rule (AC-010).
    let ok = out.starts_with("MATCH gate=short score=none turn=0 ") && out.contains(" audio=0 ") && out.matches('\n').count() == 1;
    assert!(code == Some(0) && ok, "empty request: {code:?} {out} {err}");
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
        let pinned = l.contains(&format!("git = \"{ALKOVE_URL}\"")) && l.contains(&format!("rev = \"{ALKOVE_REV}\""));
        assert!(pinned && !l.contains("branch") && !l.contains("tag"), "{l}");
        // Only the engine takes a feature, and it is exactly fma.
        assert!(!l.starts_with("alkove-engine") || l.contains("features = [\"fma\"]"), "fma must be on: {l}");
        assert_eq!(l.matches("features").count(), usize::from(l.starts_with("alkove-engine")), "{l}");
    }
    let lock = fs::read_to_string(repo_root().join("Cargo.lock")).unwrap();
    let source = format!("source = \"git+{ALKOVE_URL}?rev={ALKOVE_REV}#{ALKOVE_REV}\"");
    assert_eq!(lock.matches(&source).count(), 3, "Cargo.lock must pin all 3 alkove crates");
    assert!(!lock.contains("alkove-ai/alkove") && !lock.contains("75ea3e1f25fe81ed82a3202529fc458cdea0813a"), "the old alkove rev is still in Cargo.lock");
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
    assert!(features.contains("feature \"fma\""), "the fma feature must be on:\n{features}");
}
