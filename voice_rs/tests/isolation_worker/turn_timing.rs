//! Timing of one clip's isolation turn for the speed probe: today's Python spawn, the native batch
//! request, the stream during the hold, and release-to-text with the STT worker. Every time runs
//! from release (the whole recording in hand) to the isolated audio, or on to the text.

use std::sync::Arc;
use std::time::{Duration, Instant};

use leko_voice::isolation::oneshot::isolate_and_verify_speaker;
use leko_voice::isolation::stream_feed::{gain_first_enabled, isolate_streamed};
use leko_voice::isolation::worker_client::IsolationClient;
use leko_voice::workers::{SherpaOnnxSttWorker, SttBackend};
use serde_json::{json, Value};

use crate::stream_fixtures::hold;
use crate::{clip, median_p95, native_client, support_dir, tenth, turn_input, verdict_of, worker_bin};

pub const WARMUP: usize = 1;
pub const RUNS: usize = 5;
/// 50 ms between 50 ms blocks: a hold in real time.
const REAL_TIME: Duration = Duration::from_millis(50);
/// Time the worker gets to finish a fast-filled hold before release. The feeder's pipe holds
/// about 2 s of audio, which computes in about 110 ms.
const DRAIN: Duration = Duration::from_millis(500);

/// One timed turn.
pub struct Turn {
    pub isolated_ms: f64,
    /// Release to text; the same as `isolated_ms` when no text was asked for or on REJECT.
    pub text_ms: f64,
    pub verdict: String,
    /// The stream gave the verdict (no batch request after release).
    pub streamed: bool,
    pub text: String,
}

fn ms_since(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

/// The STT worker the app uses, run from the freshly built binary.
pub fn stt_worker() -> Arc<SherpaOnnxSttWorker> {
    std::env::set_var("LEKO_STT_WORKER_CMD", worker_bin());
    Arc::new(SherpaOnnxSttWorker::default())
}

/// Text of an isolated turn, or empty on anything but MATCH.
fn text_of(stt: Option<&Arc<SherpaOnnxSttWorker>>, verdict: &str, pcm: &[f32]) -> String {
    match stt {
        Some(stt) if verdict == "MATCH" => stt.transcribe_primary(pcm).expect("transcribe_primary"),
        _ => String::new(),
    }
}

/// Today's path: `normalize_quiet_speech`, then the talk-venv Python spawn, then STT if given.
fn python_turn(name: &str, stt: Option<&Arc<SherpaOnnxSttWorker>>) -> Turn {
    let (input, _) = turn_input(name);
    let mut pcm = input.clone();
    let t = Instant::now();
    let ok = isolate_and_verify_speaker(&mut pcm, &support_dir());
    let isolated_ms = ms_since(t);
    let verdict = verdict_of(ok, &input, &pcm).to_string();
    let text = text_of(stt, &verdict, &pcm);
    Turn { isolated_ms, text_ms: ms_since(t), verdict, streamed: false, text }
}

/// Step 2's path: the whole turn as one batch request to the native worker.
fn batch_turn(client: &IsolationClient, name: &str) -> Turn {
    let (input, _) = turn_input(name);
    let mut pcm = input.clone();
    let t = Instant::now();
    let ok = client.isolate(&mut pcm, &support_dir(), None);
    let isolated_ms = ms_since(t);
    Turn { isolated_ms, text_ms: isolated_ms, verdict: verdict_of(ok, &input, &pcm).to_string(), streamed: false, text: String::new() }
}

/// A push-to-talk turn as `main.rs` and `run_turn` run it: at press the STT prespawn and the
/// feeder start; the hold streams the raw recording (in real time, or filled at once and given
/// `DRAIN`); at release the stream's tail, or the batch request when the stream is dropped; then
/// STT on a MATCH.
fn native_turn(client: &Arc<IsolationClient>, stt: &Arc<SherpaOnnxSttWorker>, name: &str, real_time: bool) -> Turn {
    let raw = clip(name);
    let (input, gain) = turn_input(name);
    stt.prespawn_on_ptt_start();
    let (first, pace, drain) = if real_time { (0, REAL_TIME, Duration::ZERO) } else { (raw.len(), Duration::ZERO, DRAIN) };
    let feed = hold(client, &raw, first, pace, drain).expect("the feeder must start");
    let mut pcm = input.clone();
    let t = Instant::now();
    let streamed = isolate_streamed(client, feed, &mut pcm, &raw, gain, gain_first_enabled(), None);
    let ok = streamed.unwrap_or_else(|| client.isolate(&mut pcm, &support_dir(), None));
    let isolated_ms = ms_since(t);
    let verdict = verdict_of(ok, &input, &pcm).to_string();
    let text = text_of(Some(stt), &verdict, &pcm);
    Turn { isolated_ms, text_ms: ms_since(t), verdict, streamed: streamed.is_some(), text }
}

/// One cold run, 1 warm-up dropped, then 5 timed runs; the verdict must not change.
fn runs(name: &str, path: &str, mut turn: impl FnMut() -> Turn) -> (Turn, Vec<Turn>) {
    let cold = turn();
    let mut warm: Vec<Turn> = (0..WARMUP + RUNS).map(|_| turn()).collect();
    warm.drain(..WARMUP);
    let verdicts: Vec<&str> = warm.iter().map(|t| t.verdict.as_str()).collect();
    assert!(verdicts.iter().all(|v| *v == cold.verdict), "{name} {path}: verdict changed between runs: {} then {verdicts:?}", cold.verdict);
    (cold, warm)
}

/// Median, p95 and the runs, for the result files.
fn stats(times: impl Iterator<Item = f64>) -> Value {
    let times: Vec<f64> = times.collect();
    let (median, p95) = median_p95(&times);
    json!({"median_ms": tenth(median), "p95_ms": tenth(p95), "runs_ms": times.iter().map(|t| tenth(*t)).collect::<Vec<_>>()})
}

/// Today's Python spawn on one clip, as `isolation-turns-before.json` records it.
pub fn python_clip(name: &str) -> Value {
    let (input, gain) = turn_input(name);
    let (cold, warm) = runs(name, "python", || python_turn(name, None));
    let s = stats(warm.iter().map(|t| t.isolated_ms));
    println!("{name}: {} gain {gain:.3} cold {:.1} ms, warm median {} / p95 {} ms", cold.verdict, cold.isolated_ms, s["median_ms"], s["p95_ms"]);
    json!({
        "name": name,
        "samples": input.len(),
        "seconds": tenth(input.len() as f64 / 16_000.0),
        "gain": gain,
        "verdict": cold.verdict,
        "cold_ms": tenth(cold.isolated_ms),
        "runs_ms": s["runs_ms"],
        "median_ms": s["median_ms"],
        "p95_ms": s["p95_ms"],
    })
}

/// The native paths on one clip: a cold press in real time with the STT prespawn loading at the
/// same time, the batch request cold and warm, the warm stream, and release-to-text on the
/// stream against today's Python spawn plus the same STT worker.
pub fn after_clip(name: &str, stt: &Arc<SherpaOnnxSttWorker>) -> Value {
    let (input, gain) = turn_input(name);
    let press = {
        let (client, cold_stt) = (Arc::new(native_client()), stt_worker());
        let turn = native_turn(&client, &cold_stt, name, true);
        cold_stt.unload();
        turn
    };
    let client = Arc::new(native_client());
    let (batch_cold, batch) = runs(name, "batch", || batch_turn(&client, name));
    let (_, stream) = runs(name, "stream", || native_turn(&client, stt, name, false));
    let (_, python) = runs(name, "python+stt", || python_turn(name, Some(stt)));
    let used = stream.iter().all(|t| t.streamed);
    assert!(used || stream.iter().all(|t| !t.streamed), "{name}: the stream was used on some runs only");
    assert_eq!(press.verdict, batch_cold.verdict, "{name}: the cold press gave another verdict");
    let matched = batch_cold.verdict == "MATCH";
    let same_text = stream.iter().chain(&python).all(|t| t.text == python[0].text);
    assert!(!matched || same_text, "{name}: STT text differs between Python and native isolation");
    let text = |turns: &[Turn]| if matched { stats(turns.iter().map(|t| t.text_ms)) } else { Value::Null };
    json!({
        "name": name,
        "seconds": tenth(input.len() as f64 / 16_000.0),
        "gain": gain,
        "verdict": batch_cold.verdict,
        "batch": {"cold_ms": tenth(batch_cold.isolated_ms), "warm": stats(batch.iter().map(|t| t.isolated_ms))},
        "stream": {
            "used": used,
            "cold_press_ms": tenth(press.isolated_ms),
            "cold_press_streamed": press.streamed,
            "warm": stats(stream.iter().map(|t| t.isolated_ms)),
        },
        "release_to_text": {
            "python_then_stt": text(&python),
            "stream_then_stt": text(&stream),
            "stream_cold_press_ms": if matched { json!(tenth(press.text_ms)) } else { Value::Null },
            "same_text": same_text,
            "text_words": python[0].text.split_whitespace().count(),
        },
    })
}
