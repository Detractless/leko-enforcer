//! `leko-voice --isolation-worker --voiceprint <file> [--models <dir>]`: keeps the 3 alkove models
//! loaded and isolates one push-to-talk turn per request, exactly as today's Python script does.
//!
//! Protocol (version 1), one request at a time:
//! - On start, one stdout line `READY protocol=1 load_ms=.. hash_ms=..`, or `ERROR <why>` and exit 1.
//! - Request: u32 LE sample count, then that many i16 LE samples (16 kHz mono, quantized as
//!   `write_wav_16k_mono` does), read like the STT worker's requests.
//! - Reply: one stdout line that starts with the script's own line, `MATCH rms=.. ratio=..` or
//!   `REJECT rms=.. ratio=..`, then `audio=<n> compute_ms=.. reads=..`; after a MATCH line come n
//!   i16 LE isolated samples. A turn that cannot be judged (bad voiceprint, engine error) gets one
//!   `ERROR <why>` line and the worker keeps running.
//! - Bad arguments or a malformed request: one stderr line and a non-zero exit. EOF ends the worker.

use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use alkove_core::value::obj;
use alkove_core::{fp, process, Models, ProcessOptions, Value};

use crate::dictation::worker_main::read_request;
use crate::isolation::alkove_files::{load_models, models_dir, PrintCache};
use crate::isolation::verdict::{judge, line, quantize};

pub const PROTOCOL: u32 = 1;

struct Args {
    voiceprint: PathBuf,
    models: PathBuf,
}

fn parse_args(args: &[String]) -> Result<Args, String> {
    let (mut voiceprint, mut models) = (None, None);
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let mut value = || it.next().map(PathBuf::from).ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--voiceprint" => voiceprint = Some(value()?),
            "--models" => models = Some(value()?),
            other => return Err(format!("unknown isolation-worker argument: {other}")),
        }
    }
    let voiceprint = voiceprint.ok_or("--voiceprint is required")?;
    Ok(Args { voiceprint, models: models.unwrap_or_else(models_dir) })
}

/// The options the Python wrapper builds for the script's `alkove.process(...)` call:
/// `focus=False, voiceprint=vp, cue=False, normalize=False, rate=16000`, default speech params.
pub fn options_value(print: &[f32]) -> Value {
    let print = Value::Arr(print.iter().map(|&x| Value::Num(f64::from(x))).collect());
    let speech = obj([
        ("confidence", 0.5.into()),
        ("exitConfidence", 0.1.into()),
        ("startSecs", 0.2.into()),
        ("stopSecs", 0.6.into()),
    ]);
    obj([
        ("focus", obj([("print", print), ("strength", 1.0.into()), ("sample", Value::Null)])),
        ("cue", Value::Bool(false)),
        ("speech", speech),
        ("normalize", Value::Bool(false)),
        ("trace", Value::Bool(false)),
        ("rate", 16_000.0.into()),
        ("spot", Value::Null),
    ])
}

/// alkove's isolated audio for one turn, before the verdict: `process(...)` inside `fp::exact`.
pub fn engine_output(models: &Models, print: &[f32], pcm: &[f32]) -> Result<Vec<f32>, String> {
    let opts = ProcessOptions::from_value(&options_value(print)).map_err(|e| format!("options: {e}"))?;
    let part = fp::exact(|| process(models, pcm, opts)).map_err(|e| format!("alkove: {e}"))?;
    Ok(part.audio)
}

/// One finished turn: the reply line and, on MATCH, the isolated samples.
pub struct Reply {
    pub line: String,
    pub audio: Vec<i16>,
}

/// Judge one request. `Err` is a turn that could not be judged; the worker answers `ERROR`.
pub fn isolate(models: &Models, prints: &mut PrintCache, pcm: &[f32]) -> Result<Reply, String> {
    let t = Instant::now();
    let mut out = if pcm.is_empty() { Vec::new() } else { engine_output(models, prints.current()?, pcm)? };
    let v = judge(pcm, &mut out);
    let audio = if v.matched { quantize(&out) } else { Vec::new() };
    let ms = if pcm.is_empty() { 0.0 } else { t.elapsed().as_secs_f64() * 1000.0 };
    let text = format!("{} audio={} compute_ms={ms:.1} reads={}", line(&v), audio.len(), prints.reads);
    Ok(Reply { line: text, audio })
}

fn send(out: &mut impl Write, line: &str, audio: &[i16]) -> std::io::Result<()> {
    writeln!(out, "{line}")?;
    let bytes: Vec<u8> = audio.iter().flat_map(|s| s.to_le_bytes()).collect();
    out.write_all(&bytes)?;
    out.flush()
}

fn load(models: &Path) -> Result<(Models, String), String> {
    let t = Instant::now();
    let (loaded, hash_ms) = load_models(models)?;
    let load_ms = t.elapsed().as_secs_f64() * 1000.0;
    Ok((loaded, format!("READY protocol={PROTOCOL} load_ms={load_ms:.1} hash_ms={hash_ms:.1}")))
}

/// Entry point for `leko-voice --isolation-worker ...`.
pub fn run(args: &[String]) -> ExitCode {
    let args = match parse_args(args) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("[leko-voice] isolation worker: {e}");
            return ExitCode::from(2);
        }
    };
    let mut out = BufWriter::new(std::io::stdout().lock());
    let (models, ready) = match load(&args.models) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("[leko-voice] isolation worker: {e}");
            let _ = send(&mut out, &format!("ERROR {e}"), &[]);
            return ExitCode::from(1);
        }
    };
    if send(&mut out, &ready, &[]).is_err() {
        return ExitCode::from(1);
    }
    let mut prints = PrintCache::new(args.voiceprint);
    let mut input = std::io::stdin().lock();
    loop {
        let pcm = match read_request(&mut input) {
            Ok(Some(pcm)) => pcm,
            Ok(None) => return ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("[leko-voice] isolation worker: {e}");
                return ExitCode::from(1);
            }
        };
        let sent = match isolate(&models, &mut prints, &pcm) {
            Ok(reply) => send(&mut out, &reply.line, &reply.audio),
            Err(e) => send(&mut out, &format!("ERROR {}", e.replace('\n', " ")), &[]),
        };
        if sent.is_err() {
            return ExitCode::from(1);
        }
    }
}
