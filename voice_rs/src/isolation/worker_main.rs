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
//!
//! Stream ops (during the hold), told apart from a batch request by a header above the sample
//! limit: [`OP_START`] opens one alkove `Processor` with the current print; [`OP_PUSH`], then a
//! u32 count and that many samples, pushes them inside `fp::exact`; [`OP_END`], then the tail the
//! same way, pushes the tail, calls `end()`, joins the parts, trims or pads them to the input
//! length as `process()` does, and replies like a batch request (plus `stream=1 push_ms=..`).
//! START and PUSH get no reply; an error during the stream is kept and sent as `ERROR` at END.
//! [`OP_END_GAIN`], then the f32 LE bits of a quiet turn's gain, then the tail, ends a stream of
//! the raw recording: the gain goes on the isolated audio (clamped to plus or minus 1) and the
//! verdict and gating run against the gained input (plus `gain=..` on the line).
//! A batch request drops any open stream.

use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use alkove_core::value::obj;
use alkove_core::{fp, process, Models, Part, ProcessOptions, Processor, Value};

use crate::dictation::worker_main::quantize_sample;
use crate::dictation::worker_main::MAX_SAMPLES;
use crate::isolation::alkove_files::{load_models, models_dir, PrintCache};
use crate::isolation::verdict::{judge, line, quantize};

pub const PROTOCOL: u32 = 1;
pub const OP_START: u32 = 0xFFFF_FF01;
pub const OP_PUSH: u32 = 0xFFFF_FF02;
pub const OP_END: u32 = 0xFFFF_FF03;
pub const OP_END_GAIN: u32 = 0xFFFF_FF04;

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

/// The verdict, gating and 16-bit rounding on alkove's output for the whole turn.
fn verdict_reply(pcm: &[f32], mut out: Vec<f32>, t: Instant, reads: u32, extra: &str) -> Reply {
    let v = judge(pcm, &mut out);
    let audio = if v.matched { quantize(&out) } else { Vec::new() };
    let ms = if pcm.is_empty() { 0.0 } else { t.elapsed().as_secs_f64() * 1000.0 };
    let text = format!("{} audio={} compute_ms={ms:.1} reads={reads}{extra}", line(&v), audio.len());
    Reply { line: text, audio }
}

/// Judge one request. `Err` is a turn that could not be judged; the worker answers `ERROR`.
pub fn isolate(models: &Models, prints: &mut PrintCache, pcm: &[f32]) -> Result<Reply, String> {
    let t = Instant::now();
    let out = if pcm.is_empty() { Vec::new() } else { engine_output(models, prints.current()?, pcm)? };
    Ok(verdict_reply(pcm, out, t, prints.reads, ""))
}

/// One turn fed during the hold: the input so far, alkove's parts so far, and the first error.
struct Stream {
    engine: Result<Processor, String>,
    input: Vec<f32>,
    out: Part,
    push_ms: f64,
}

impl Stream {
    /// A `Processor` with the options `process()` uses, made inside `fp::exact`.
    fn open(models: &Models, prints: &mut PrintCache) -> Stream {
        let engine = prints.current().and_then(|print| {
            let opts = ProcessOptions::from_value(&options_value(print)).map_err(|e| format!("options: {e}"))?;
            let opts = ProcessOptions { rate: 16_000.0, ..opts };
            fp::exact(|| Processor::new(models, opts)).map_err(|e| format!("alkove: {e}"))
        });
        Stream { engine, input: Vec::new(), out: Part::default(), push_ms: 0.0 }
    }

    fn push(&mut self, pcm: &[f32]) {
        if self.input.len() + pcm.len() > MAX_SAMPLES as usize {
            self.engine = Err(format!("stream is over the {MAX_SAMPLES} sample limit"));
            return;
        }
        let t = Instant::now();
        self.input.extend_from_slice(pcm);
        if let Ok(p) = &mut self.engine {
            match fp::exact(|| p.push(pcm)) {
                Ok(part) => self.out = std::mem::take(&mut self.out).join(part),
                Err(e) => self.engine = Err(format!("alkove: {e}")),
            }
        }
        self.push_ms += t.elapsed().as_secs_f64() * 1000.0;
    }

    /// Push the tail, close the `Processor` and judge the whole turn; a quiet turn's `gain` (not
    /// 1) goes on after isolation.
    fn end(mut self, tail: &[f32], gain: f32, reads: u32) -> Result<Reply, String> {
        let t = Instant::now();
        let before = self.push_ms;
        self.push(tail);
        let mut engine = self.engine?;
        let mut out = if self.input.is_empty() {
            Vec::new()
        } else {
            let last = fp::exact(|| engine.end()).map_err(|e| format!("alkove: {e}"))?;
            let mut audio = self.out.join(last).audio;
            audio.resize(self.input.len(), 0.0);
            audio
        };
        let gained = (gain != 1.0).then(|| apply_gain(&self.input, &mut out, gain));
        let extra = match gained {
            Some(_) => format!(" stream=1 push_ms={before:.1} gain={gain:.4}"),
            None => format!(" stream=1 push_ms={before:.1}"),
        };
        Ok(verdict_reply(gained.as_deref().unwrap_or(&self.input), out, t, reads, &extra))
    }
}

/// Step 5's quiet-turn order: the gain goes on the isolated raw audio, clamped to plus or minus
/// 1. The gained input the verdict and gating judge it against is `normalize_quiet_speech`'s
/// (gain, then clamp to plus or minus 0.98), quantized as today's batch request of it would be.
fn apply_gain(input: &[f32], out: &mut [f32], gain: f32) -> Vec<f32> {
    for s in out.iter_mut() {
        *s = (*s * gain).clamp(-1.0, 1.0);
    }
    input.iter().map(|&s| f32::from(quantize_sample((s * gain).clamp(-0.98, 0.98))) / 32768.0).collect()
}

enum Request {
    Batch(Vec<f32>),
    Start,
    Push(Vec<f32>),
    /// The tail and the turn's gain (1 for [`OP_END`]).
    End(Vec<f32>, f32),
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
    let mut stream: Option<Stream> = None;
    loop {
        let request = match read_op(&mut input) {
            Ok(Some(r)) => r,
            Ok(None) => return ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("[leko-voice] isolation worker: {e}");
                return ExitCode::from(1);
            }
        };
        let result = match request {
            Request::Batch(pcm) => {
                stream = None;
                isolate(&models, &mut prints, &pcm)
            }
            Request::Start => {
                stream = Some(Stream::open(&models, &mut prints));
                continue;
            }
            Request::Push(pcm) => {
                if let Some(s) = stream.as_mut() {
                    s.push(&pcm);
                }
                continue;
            }
            Request::End(tail, gain) => match stream.take() {
                Some(s) => s.end(&tail, gain, prints.reads),
                None => Err("no open stream".to_string()),
            },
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
