//! Hold-stream helpers for the streaming tests: the batch result a clip must match, a real worker
//! fed through the stream ops, and a mic buffer the client's feeder reads while a test appends.

use std::io::{BufReader, Write};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use leko_voice::audio::MicSamples;
use leko_voice::dictation::worker_main::quantize_sample;
use leko_voice::isolation::stream_feed::{self, HoldFeed};
use leko_voice::isolation::worker_client::IsolationClient;
use leko_voice::isolation::worker_main::{OP_END, OP_PUSH, OP_START};
use leko_voice::isolation::worker_reply::{read_event, Event};
use serde_json::{json, Value};

use crate::{as_i16, native_client, sha_i16, support_dir, turn_input, verdict_of, worker_bin};

/// 50 ms at 16 kHz: one feeder tick of new samples during a hold.
pub const BLOCK: usize = 800;
/// A 1.5 s backlog, the first push after a cold start.
pub const BACKLOG: usize = 24_000;
/// Largest push the feeder sends.
const MAX_PUSH: usize = 16_000;

/// True when a worker reply line came from a stream: the hold already did the split, so the
/// release after the button went up (`release_ms`) is shorter than the whole split (`split_ms`).
/// A batch turn has the two equal. (The v1 `stream=1` marker is gone from the v2 reply.)
pub fn streamed(line: &str) -> bool {
    let field = |key: &str| line.split_whitespace().find_map(|w| w.strip_prefix(key)).and_then(|v| v.parse::<f64>().ok());
    matches!((field("release_ms="), field("split_ms=")), (Some(release), Some(split)) if release + 1.0 < split)
}

/// Verdict and isolated SHA-256 (null unless MATCH) that the batch path gives a clip with the
/// user's print. The verdict is the timbre gate's (AC-009): the user's own voice is MATCH even in
/// `03-long`, where the old RMS rule in `python_reference.json` said REJECT. The samples come from
/// a fresh batch request. A stream must still equal its batch exactly.
pub fn batch_result(name: &str) -> (String, Value) {
    let (input, _) = turn_input(name);
    let mut turn = input.clone();
    let ok = native_client().isolate(&mut turn, &support_dir(), None);
    let got = turn_result(ok, &input, &turn);
    assert_eq!(got.0, "MATCH", "{name}: the timbre gate must pass the user's own voice");
    got
}

/// Verdict and isolated SHA-256 (null unless MATCH) of one turn after the client changed it.
pub fn turn_result(ok: bool, input: &[f32], turn: &[f32]) -> (String, Value) {
    let verdict = verdict_of(ok, input, turn);
    let sha = if verdict == "MATCH" { json!(sha_i16(&as_i16(turn))) } else { Value::Null };
    (verdict.to_string(), sha)
}

/// One stream op with its samples, quantized as a batch request is.
fn frame(op: u32, pcm: &[f32]) -> Vec<u8> {
    let mut bytes = op.to_le_bytes().to_vec();
    bytes.extend((pcm.len() as u32).to_le_bytes());
    bytes.extend(pcm.iter().flat_map(|&s| quantize_sample(s).to_le_bytes()));
    bytes
}

/// The bytes of a whole hold: START, the first `first` samples in pushes of at most 16000 (a
/// cold-start backlog), the rest in 50 ms pushes, and END carrying the last 50 ms.
pub fn hold_bytes(pcm: &[f32], first: usize) -> Vec<u8> {
    let tail_at = pcm.len().saturating_sub(BLOCK);
    let mut bytes = OP_START.to_le_bytes().to_vec();
    let mut at = 0;
    while at < tail_at {
        let size = if at < first { (first - at).min(MAX_PUSH) } else { BLOCK };
        let end = (at + size).min(tail_at);
        bytes.extend(frame(OP_PUSH, &pcm[at..end]));
        at = end;
    }
    bytes.extend(frame(OP_END, &pcm[tail_at..]));
    bytes
}

/// Send `bytes` to a fresh worker with the user's print and read its one reply. The reply line
/// and audio, or the `ERROR` reason.
pub fn raw_reply(bytes: &[u8]) -> Result<(String, Vec<i16>), String> {
    let mut child = Command::new(worker_bin())
        .args(["--isolation-worker", "--voiceprint"])
        .arg(support_dir().join("voiceprint.json"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    assert!(matches!(read_event(&mut out), Event::Ready), "the worker sent no ready line");
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(bytes).unwrap();
    stdin.flush().unwrap();
    let event = read_event(&mut out);
    drop(stdin);
    let _ = child.wait();
    match event {
        Event::Turn { line, audio } => Ok((line, audio)),
        Event::Refused(why) => Err(why),
        Event::Broken(why) => panic!("the worker broke: {why}"),
        Event::Ready => panic!("a second ready line"),
    }
}

/// Stream a whole clip through a fresh worker: verdict, isolated SHA-256 (null unless MATCH)
/// and the reply line.
pub fn raw_stream(pcm: &[f32], first: usize) -> (String, Value, String) {
    let (line, audio) = raw_reply(&hold_bytes(pcm, first)).unwrap_or_else(|why| panic!("stream refused: {why}"));
    let verdict = line.split_whitespace().next().unwrap_or_default().to_string();
    let sha = if verdict == "MATCH" { json!(sha_i16(&audio)) } else { Value::Null };
    (verdict, sha, line)
}

/// A recording that grows while the client's feeder streams it, like the mic buffer.
pub struct FakeMic {
    shared: Arc<Mutex<Vec<f32>>>,
}

impl FakeMic {
    pub fn with(pcm: &[f32]) -> FakeMic {
        FakeMic { shared: Arc::new(Mutex::new(pcm.to_vec())) }
    }

    pub fn samples(&self) -> MicSamples {
        MicSamples::new(Arc::clone(&self.shared))
    }

    pub fn append(&self, pcm: &[f32]) {
        self.shared.lock().unwrap().extend_from_slice(pcm);
    }
}

/// Wait until the feeder has sent `n` samples (20 s limit).
pub fn wait_fed(feed: &HoldFeed, n: usize, what: &str) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while feed.fed_samples() < n {
        assert!(Instant::now() < deadline, "{what}: the feeder sent {} of {n} samples", feed.fed_samples());
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Start a hold on `recording` as push-to-talk does: `first` samples are already in the buffer
/// when the feeder starts, then 50 ms blocks are appended every `tick` until the last 50 ms.
/// Waits until the feeder has sent everything but that last block, then lets the worker finish
/// computing (`drain`) and appends it, so the caller's release finds a 50 ms tail. None when the
/// feeder did not start.
pub fn hold(client: &Arc<IsolationClient>, recording: &[f32], first: usize, tick: Duration, drain: Duration) -> Option<HoldFeed> {
    let tail_at = recording.len().saturating_sub(BLOCK);
    let first = first.min(tail_at);
    let mic = FakeMic::with(&recording[..first]);
    let feed = stream_feed::start(client, mic.samples(), &support_dir())?;
    for block in recording[first..tail_at].chunks(BLOCK) {
        std::thread::sleep(tick);
        mic.append(block);
    }
    wait_fed(&feed, tail_at, "hold");
    std::thread::sleep(drain);
    mic.append(&recording[tail_at..]);
    Some(feed)
}
