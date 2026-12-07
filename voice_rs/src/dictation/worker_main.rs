//! `leko-voice --stt-worker`: keeps one Kroko recognizer loaded and decodes requests from stdin.
//!
//! Protocol (version 1), one request at a time:
//! - On start, one stdout line: `{"ready":true,"load_ms":..,"version":..,"protocol":1}`,
//!   or `{"ready":false,"error":..}` and exit code 1.
//! - Request: u32 LE sample count, then that many i16 LE samples (16 kHz mono).
//! - Reply: one stdout line `{"text":..,"decode_ms":..}`, or `{"error":..}`.
//! - EOF on stdin ends the worker.

use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use serde_json::json;

use crate::dictation::sherpa_ffi::{library_path, Recognizer, RecognizerSettings, SherpaApi};

pub const PROTOCOL: u64 = 1;
/// About 11 minutes at 16 kHz; anything larger is a broken request.
pub const MAX_SAMPLES: u32 = 16_000 * 660;

fn parse_settings(args: &[String]) -> Result<RecognizerSettings, String> {
    let mut s = RecognizerSettings {
        model_dir: PathBuf::new(),
        num_threads: 2,
        decoding_method: "greedy_search".to_string(),
        max_active_paths: 4,
        debug: false,
    };
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let mut value = || it.next().cloned().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--model-dir" => s.model_dir = PathBuf::from(value()?),
            "--threads" => s.num_threads = value()?.parse().map_err(|_| "bad --threads".to_string())?,
            "--decoding-method" => s.decoding_method = value()?,
            "--max-active-paths" => s.max_active_paths = value()?.parse().map_err(|_| "bad --max-active-paths".to_string())?,
            "--debug" => s.debug = true,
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
    // Same scale as sherpa's WAV reader, so the one-shot and persistent paths see equal samples.
    Ok(Some(raw.chunks_exact(2).map(|b| f32::from(i16::from_le_bytes([b[0], b[1]])) / 32768.0).collect()))
}

/// Entry point for `leko-voice --stt-worker ...`.
pub fn run(args: &[String]) -> ExitCode {
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    let t0 = Instant::now();
    let loaded = parse_settings(args).and_then(|s| {
        let api = SherpaApi::load(&library_path())?;
        Ok((api, s))
    });
    let (api, settings) = match loaded {
        Ok(v) => v,
        Err(e) => {
            say(&mut out, &json!({"ready": false, "error": e}));
            return ExitCode::from(1);
        }
    };
    let recognizer = match Recognizer::create(&api, &settings) {
        Ok(r) => r,
        Err(e) => {
            say(&mut out, &json!({"ready": false, "error": e}));
            return ExitCode::from(1);
        }
    };
    let load_ms = t0.elapsed().as_millis() as u64;
    if !say(&mut out, &json!({"ready": true, "load_ms": load_ms, "version": api.version(), "protocol": PROTOCOL})) {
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
        let t = Instant::now();
        let reply = if samples.is_empty() {
            json!({"text": "", "decode_ms": 0})
        } else {
            match recognizer.decode(&samples) {
                Ok(text) => json!({"text": text, "decode_ms": t.elapsed().as_millis() as u64}),
                Err(e) => json!({"error": e}),
            }
        };
        if !say(&mut out, &reply) {
            return ExitCode::from(1);
        }
    }
}
