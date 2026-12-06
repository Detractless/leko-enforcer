//! One-shot Kroko path: spawn `sherpa-onnx-offline` per turn on a temp WAV and parse its JSON line.
//! Also the fallback when the persistent worker cannot start or fails mid-turn.

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::Value;

const SAMPLE_RATE: u32 = 16_000;

/// Quantize one f32 sample to 16-bit PCM exactly as the WAV writer stores it.
pub fn quantize_sample(s: f32) -> i16 {
    (s.clamp(-1.0, 1.0) * 32767.0) as i16
}

/// Write 16 kHz mono f32 PCM as a 16-bit signed LE WAV file.
pub fn write_wav_16k_mono(path: &Path, pcm: &[f32]) -> Result<(), String> {
    let data_bytes = (pcm.len() * 2) as u32;
    let mut f = File::create(path).map_err(|e| format!("create wav failed: {e}"))?;
    // One buffer and one write: a write per sample cost about 1 s on a 60 s clip.
    let mut wav = Vec::with_capacity(44 + pcm.len() * 2);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    wav.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in pcm {
        wav.extend_from_slice(&quantize_sample(s).to_le_bytes());
    }
    f.write_all(&wav).map_err(|e| e.to_string())
}

/// The `sherpa-onnx-offline` binary: `LEKO_STT_WORKER_BIN`, else `~/bin/sherpa-onnx-offline`, else PATH.
fn sherpa_cli_bin() -> PathBuf {
    if let Some(bin) = std::env::var_os("LEKO_STT_WORKER_BIN") {
        return PathBuf::from(bin);
    }
    let home_bin = PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".to_string())).join("bin/sherpa-onnx-offline");
    if home_bin.is_file() {
        home_bin
    } else {
        PathBuf::from("sherpa-onnx-offline")
    }
}

/// Text of the last JSON line holding `"text"` in the CLI's stdout then stderr, trimmed; empty if none.
pub fn parse_sherpa_output(stdout: &[u8], stderr: &[u8]) -> String {
    let combined = format!("{}\n{}", String::from_utf8_lossy(stdout), String::from_utf8_lossy(stderr));
    for line in combined.lines().rev() {
        let trimmed = line.trim();
        if trimmed.starts_with('{') {
            if let Ok(v) = serde_json::from_str::<Value>(trimmed) {
                if let Some(t) = v.get("text").and_then(|s| s.as_str()) {
                    return t.trim().to_string();
                }
            }
        }
    }
    String::new()
}

/// Run `sherpa-onnx-offline` on a 16 kHz mono buffer via a short-lived temp WAV and parse JSON `text`.
pub fn run_sherpa_offline(model_dir: &Path, audio_16k: &[f32], stamp: u64) -> Result<String, String> {
    run_sherpa_offline_cancellable(model_dir, audio_16k, stamp, None)
}

/// Cancellable variant of [`run_sherpa_offline`]; kills `sherpa-onnx-offline` if `cancel` is set.
pub fn run_sherpa_offline_cancellable(model_dir: &Path, audio_16k: &[f32], stamp: u64, cancel: Option<&AtomicBool>) -> Result<String, String> {
    if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
        return Err("sherpa-onnx-offline cancelled".to_string());
    }
    if audio_16k.is_empty() {
        return Ok(String::new());
    }
    let bin = sherpa_cli_bin();
    let tokens = model_dir.join("tokens.txt");
    let encoder = model_dir.join("encoder.onnx");
    let decoder = model_dir.join("decoder.onnx");
    let joiner = model_dir.join("joiner.onnx");
    if !tokens.is_file() || !encoder.is_file() {
        return Err(format!("STT model files missing in {}", model_dir.display()));
    }
    let tmp = std::env::temp_dir().join(format!("leko-stt-{}-{}.wav", std::process::id(), stamp));
    write_wav_16k_mono(&tmp, audio_16k)?;
    let mut cmd = std::process::Command::new(&bin);
    cmd.arg(format!("--tokens={}", tokens.display()))
        .arg(format!("--encoder={}", encoder.display()))
        .arg(format!("--decoder={}", decoder.display()));
    if joiner.is_file() {
        cmd.arg(format!("--joiner={}", joiner.display()));
    }
    cmd.arg(&tmp);
    let out = crate::audio::run_with_timeout(cmd, 15_000, "sherpa-onnx-offline", cancel);
    let _ = std::fs::remove_file(&tmp);
    let out = out?;
    if !out.status.success() {
        return Err(format!("STT binary exited with {}", out.status));
    }
    Ok(parse_sherpa_output(&out.stdout, &out.stderr))
}
