//! `leko-voice --isolation-worker --voiceprint <file> [--models <dir>]`: keeps the alkove models
//! and one warm Focus loaded and splits, gates and blends one push-to-talk turn per request.
//!
//! Protocol (version 2), one request at a time:
//! - On start, one stdout line `READY protocol=2 load_ms=.. hash_ms=..`, or `ERROR <why>` and exit 1.
//! - Batch request: u32 LE sample count, then that many i16 LE samples (16 kHz mono, quantized as
//!   `write_wav_16k_mono` does), read like the STT worker's requests.
//! - Reply: one stdout line starting `MATCH ` or `REJECT `, then `gate=.. score=.. turn=..
//!   mode=.. ratio=.. audio=<n> release_ms=.. split_ms=.. compute_ms=.. rebuilds=..`; after a
//!   MATCH line come n i16 LE samples (the blend). REJECT is another voice and has no samples.
//!   A turn that cannot be judged gets one `ERROR <why>` line and the worker keeps running.
//! - Bad arguments or a malformed request: one stderr line and a non-zero exit. EOF ends the worker.
//!
//! Stream ops (during the hold), told apart from a batch request by a header above the sample
//! limit: [`OP_START`] starts a turn (a changed `voiceprint.json` or `voice_sample.wav` is read
//! again here and Focus rebuilt); [`OP_PUSH`], then a u32 count and that many samples, feeds
//! Focus; [`OP_END`], then the tail the same way, ends the turn at gain 1 and replies like a
//! batch request. [`OP_END_GAIN`], then the f32 LE bits of a quiet turn's gain, then the tail,
//! ends a stream of the raw recording: the gain goes on once, on the blend, and the gate verifies
//! the gained turn. [`OP_TEXT`], then a u32 flag (1 when Kroko heard real words), tells the
//! worker the text verdict of the last turn for enrollment; it gets no reply.
//! START and PUSH get no reply. A batch request drops any open stream.

use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use alkove_core::value::obj;
use alkove_core::{fp, process, Models, ProcessOptions, Value};

use crate::dictation::worker_main::MAX_SAMPLES;
use crate::isolation::alkove_files::{load_models, models_dir};
use crate::isolation::speaker_gate::turn_engine::{Reply, TurnEngine};

pub const PROTOCOL: u32 = 2;
pub const OP_START: u32 = 0xFFFF_FF01;
pub const OP_PUSH: u32 = 0xFFFF_FF02;
pub const OP_END: u32 = 0xFFFF_FF03;
pub const OP_END_GAIN: u32 = 0xFFFF_FF04;
pub const OP_TEXT: u32 = 0xFFFF_FF05;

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
/// Kept as the reference the parity tests compare the warm split against.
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

/// alkove's isolated audio for one turn with a fresh `Processor` (today's per-turn cost):
/// `process(...)` inside `fp::exact`.
pub fn engine_output(models: &Models, print: &[f32], pcm: &[f32]) -> Result<Vec<f32>, String> {
    let opts = ProcessOptions::from_value(&options_value(print)).map_err(|e| format!("options: {e}"))?;
    let part = fp::exact(|| process(models, pcm, opts)).map_err(|e| format!("alkove: {e}"))?;
    Ok(part.audio)
}

enum Request {
    Batch(Vec<f32>),
    Start,
    Push(Vec<f32>),
    /// The tail and the turn's gain (1 for [`OP_END`]).
    End(Vec<f32>, f32),
    Text(bool),
}

/// A u32 LE, or None at EOF (a partial header counts as EOF, as for the STT worker).
fn read_u32(input: &mut impl Read) -> Result<Option<u32>, String> {
    let mut b = [0u8; 4];
    match input.read_exact(&mut b) {
        Ok(()) => Ok(Some(u32::from_le_bytes(b))),
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => Ok(None),
        Err(e) => Err(format!("read header: {e}")),
    }
}

/// `n` i16 LE samples, scaled as the STT worker's `read_request` does.
fn read_samples(input: &mut impl Read, n: u32) -> Result<Vec<f32>, String> {
    if n > MAX_SAMPLES {
        return Err(format!("request of {n} samples is over the {MAX_SAMPLES} limit"));
    }
    let mut raw = vec![0u8; n as usize * 2];
    input.read_exact(&mut raw).map_err(|e| format!("read samples: {e}"))?;
    Ok(raw.chunks_exact(2).map(|b| f32::from(i16::from_le_bytes([b[0], b[1]])) / 32768.0).collect())
}

/// A stream op's u32 count and samples.
fn read_counted(input: &mut impl Read) -> Result<Vec<f32>, String> {
    match read_u32(input)? {
        Some(n) => read_samples(input, n),
        None => Err("stream op cut short".to_string()),
    }
}

/// The next request, or None at EOF.
fn read_op(input: &mut impl Read) -> Result<Option<Request>, String> {
    let Some(head) = read_u32(input)? else { return Ok(None) };
    match head {
        n if n <= MAX_SAMPLES => Ok(Some(Request::Batch(read_samples(input, n)?))),
        OP_START => Ok(Some(Request::Start)),
        OP_PUSH => Ok(Some(Request::Push(read_counted(input)?))),
        OP_END => Ok(Some(Request::End(read_counted(input)?, 1.0))),
        OP_END_GAIN => {
            let gain = read_u32(input)?.map(f32::from_bits).ok_or("stream op cut short")?;
            if !(gain.is_finite() && gain > 0.0) {
                return Err(format!("bad turn gain {gain}"));
            }
            Ok(Some(Request::End(read_counted(input)?, gain)))
        }
        OP_TEXT => Ok(Some(Request::Text(read_u32(input)?.ok_or("stream op cut short")? != 0))),
        n => Err(format!("request of {n} samples is over the {MAX_SAMPLES} limit")),
    }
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
    let started = load(&args.models).and_then(|(models, ready)| {
        let dir = args.voiceprint.parent().map(Path::to_path_buf).unwrap_or_default();
        TurnEngine::new(&models, dir).map(|engine| (engine, ready))
    });
    let (mut engine, ready) = match started {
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
    let mut input = std::io::stdin().lock();
    let mut open = false;
    loop {
        let request = match read_op(&mut input) {
            Ok(Some(r)) => r,
            Ok(None) => return ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("[leko-voice] isolation worker: {e}");
                return ExitCode::from(1);
            }
        };
        let result: Result<Reply, String> = match request {
            Request::Batch(pcm) => {
                open = false;
                Ok(engine.batch(&pcm))
            }
            Request::Start => {
                engine.begin();
                open = true;
                continue;
            }
            Request::Push(pcm) => {
                if open {
                    engine.push(&pcm);
                }
                continue;
            }
            Request::End(tail, gain) if open => {
                open = false;
                Ok(engine.end(&tail, gain))
            }
            Request::End(..) => Err("no open stream".to_string()),
            Request::Text(ok) => {
                engine.set_text(ok);
                continue;
            }
        };
        let sent = match result {
            Ok(reply) => send(&mut out, &reply.line, &reply.audio),
            Err(e) => send(&mut out, &format!("ERROR {}", e.replace('\n', " ")), &[]),
        };
        if sent.is_err() {
            return ExitCode::from(1);
        }
    }
}
