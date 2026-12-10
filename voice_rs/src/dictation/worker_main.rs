//! `leko-voice --stt-worker`: keeps one Kroko model loaded (pure Rust `msi-kroko-stt`, memory
//! mapped from the `.krokom` file) and decodes requests from stdin. The model lives only in this
//! child, so killing the child gives all of its memory back to the OS.
//!
//! Protocol (version 1), one request at a time:
//! - On start, one stdout line: `{"ready":true,"load_ms":..,"version":..,"protocol":1}`,
//!   or `{"ready":false,"error":..}` and exit code 1.
//! - Request: u32 LE sample count, then that many i16 LE samples (16 kHz mono).
//! - Reply: one stdout line `{"text":..,"decode_ms":..}`, or `{"error":..}`.
//! - EOF on stdin ends the worker.

use std::io::{Read, Write};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use serde_json::json;

use crate::dictation::kroko_model_file::{check_model_file, load_failure};

pub const PROTOCOL: u64 = 1;
/// About 11 minutes at 16 kHz; anything larger is a broken request.
pub const MAX_SAMPLES: u32 = 16_000 * 660;

/// Quantize one f32 sample to 16-bit PCM exactly as the WAV writer stores it.
pub fn quantize_sample(s: f32) -> i16 {
    (s.clamp(-1.0, 1.0) * 32767.0) as i16
}

/// Below this level (about -80 dBFS) a clip is treated as silence and never decoded.
pub const SILENCE_LEVEL: f32 = 1e-4;

/// True for an empty clip or one whose every sample is at or below [`SILENCE_LEVEL`]. The model
/// would turn digital silence into a filler word ("Mm."), which must not reach the user's text.
pub fn is_silent(samples: &[f32]) -> bool {
    samples.iter().all(|s| s.abs() <= SILENCE_LEVEL)
}

struct Settings {
    model_dir: PathBuf,
    threads: usize,
}

fn parse_settings(args: &[String]) -> Result<Settings, String> {
    let mut s = Settings { model_dir: PathBuf::new(), threads: 2 };
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let mut value = || it.next().cloned().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--model-dir" => s.model_dir = PathBuf::from(value()?),
            "--threads" => s.threads = value()?.parse().map_err(|_| "bad --threads".to_string())?,
            other => return Err(format!("unknown stt-worker argument: {other}")),
        }
    }
    if s.model_dir.as_os_str().is_empty() {
        return Err("--model-dir is required".to_string());
    }
    Ok(s)
}

fn say(out: &mut impl Write, line: &serde_json::Value) -> bool {
    writeln!(out, "{line}").and_then(|_| out.flush()).is_ok()
}

/// Read one request. `Ok(None)` is a clean EOF between requests. The isolation worker reads its
/// requests the same way.
pub fn read_request(input: &mut impl Read) -> Result<Option<Vec<f32>>, String> {
    let mut len = [0u8; 4];
    match input.read_exact(&mut len) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(format!("read length: {e}")),
    }
    let n = u32::from_le_bytes(len);
    if n > MAX_SAMPLES {
        return Err(format!("request of {n} samples is over the {MAX_SAMPLES} limit"));
    }
    let mut raw = vec![0u8; n as usize * 2];
    input.read_exact(&mut raw).map_err(|e| format!("read samples: {e}"))?;
    // i16 over 32768, the scale of a 16-bit WAV read, so a file and a request give equal samples.
    Ok(Some(raw.chunks_exact(2).map(|b| f32::from(i16::from_le_bytes([b[0], b[1]])) / 32768.0).collect()))
}

/// Open the model read only. A panic inside the loader becomes the same plain error.
fn open_model(settings: &Settings) -> Result<msi_kroko_stt::KrokoModel, String> {
    let path = check_model_file(&settings.model_dir)?;
    match catch_unwind(AssertUnwindSafe(|| msi_kroko_stt::open(&path))) {
        Ok(Ok(model)) => Ok(model),
        Ok(Err(e)) => Err(load_failure(&path, &e.to_string())),
        Err(_) => Err(load_failure(&path, "the loader panicked")),
    }
}

fn decode(model: &msi_kroko_stt::KrokoModel, samples: &[f32]) -> serde_json::Value {
    let t = Instant::now();
    match catch_unwind(AssertUnwindSafe(|| model.transcribe(samples).text)) {
        Ok(text) => json!({"text": text, "decode_ms": t.elapsed().as_millis() as u64}),
        Err(_) => json!({"error": "the Kroko decoder panicked"}),
    }
}

/// Entry point for `leko-voice --stt-worker ...`.
pub fn run(args: &[String]) -> ExitCode {
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    let t0 = Instant::now();
    let loaded = parse_settings(args).and_then(|s| {
        // Set before the first parallel call; the worker is still single threaded here.
        std::env::set_var("RAYON_NUM_THREADS", s.threads.max(1).to_string());
        open_model(&s)
    });
    let model = match loaded {
        Ok(m) => m,
        Err(e) => {
            say(&mut out, &json!({"ready": false, "error": e}));
            return ExitCode::from(1);
        }
    };
    let load_ms = t0.elapsed().as_millis() as u64;
    if !say(&mut out, &json!({"ready": true, "load_ms": load_ms, "version": "msi-kroko-stt", "protocol": PROTOCOL})) {
        return ExitCode::from(1);
    }
    let stdin = std::io::stdin();
    let mut input = stdin.lock();
    loop {
        let samples = match read_request(&mut input) {
            Ok(Some(s)) => s,
            Ok(None) => return ExitCode::SUCCESS,
            Err(e) => {
                say(&mut out, &json!({"error": e}));
                return ExitCode::from(1);
            }
        };
        let reply = if is_silent(&samples) { json!({"text": "", "decode_ms": 0}) } else { decode(&model, &samples) };
        if !say(&mut out, &reply) {
            return ExitCode::from(1);
        }
    }
}
