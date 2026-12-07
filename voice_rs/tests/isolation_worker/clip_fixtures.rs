//! The probe clips, paths and hashes the isolation tests share: clip loading as `run_turn` hands
//! audio to isolation, the real worker binary and client, and the result-file number helpers.

use std::path::PathBuf;
use std::process::Command;

use leko_voice::audio::{normalize_quiet_speech, read_wav_pcm};
use leko_voice::isolation::alkove_files::models_dir;
use leko_voice::isolation::worker_client::IsolationClient;
use sha2::{Digest, Sha256};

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
