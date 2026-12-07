//! Native isolation during the hold. From push-to-talk start a feeder thread keeps `fed_offset`
//! and every 50 ms sends the mic samples after it to the warm worker (same 16-bit quantization as
//! a batch request, at most 16000 per push), holding the worker for the whole hold. Before the
//! worker's ready line nothing is sent: the samples wait in the mic buffer and the first send
//! catches up from 0. On release the turn sends only the tail and the worker calls `end()`.
//! The feeder streams the raw recording; for a quiet turn (gain not 1) END carries the gain and
//! the worker applies it after isolation (`LEKO_ISOLATION_GAIN_FIRST=0` drops the stream of a
//! quiet turn instead). Fed samples that are not a prefix of the recording, a worker that broke
//! or changed, or a refused stream drop it and the turn sends the batch request instead.
//! Cancel or a new press drops the feed. `LEKO_ISOLATION_STREAM=0` turns streaming off.

use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::audio::MicSamples;
use crate::isolation::worker_client::{request_bytes, IsolationClient, WorkerChild};
use crate::isolation::worker_main::{OP_END, OP_END_GAIN, OP_PUSH, OP_START};
use crate::isolation::worker_reply::{Failure, TURN_LIMIT};

const FEED_EVERY: Duration = Duration::from_millis(50);
/// Largest push, so a cold-start backlog is caught up in 1 s blocks.
const MAX_PUSH: usize = 16_000;

/// Streaming is on unless `LEKO_ISOLATION_STREAM=0`.
pub fn stream_enabled() -> bool {
    std::env::var("LEKO_ISOLATION_STREAM").map_or(true, |v| v.trim() != "0")
}

/// Quiet turns keep the stream and get the gain after isolation unless `LEKO_ISOLATION_GAIN_FIRST=0`.
pub fn gain_first_enabled() -> bool {
    std::env::var("LEKO_ISOLATION_GAIN_FIRST").map_or(true, |v| v.trim() != "0")
}

/// The feeder of one hold. Dropping it (cancel, a new press) stops the feeder without waiting.
pub struct HoldFeed {
    stop: Sender<()>,
    thread: Option<JoinHandle<Option<u32>>>,
    fed: Arc<AtomicUsize>,
}

impl HoldFeed {
    /// Samples sent to the worker so far (`fed_offset`).
    pub fn fed_samples(&self) -> usize {
        self.fed.load(Ordering::Acquire)
    }

    /// Stop feeding and wait until the feeder lets go of the worker. The final `fed_offset` and
    /// the pid of the worker holding the stream, or None when the stream broke or never started.
    fn finish(mut self) -> Option<(usize, u32)> {
        let _ = self.stop.send(());
        let pid = self.thread.take()?.join().ok().flatten()?;
        Some((self.fed_samples(), pid))
    }
}

impl Drop for HoldFeed {
    fn drop(&mut self) {
        let _ = self.stop.send(());
    }
}

/// Start feeding `mic` to the warm worker for this hold, spawning the worker when needed. None
/// with streaming or native isolation off, or without `voiceprint.json` or a model file.
pub fn start(client: &Arc<IsolationClient>, mic: MicSamples, support_dir: &Path) -> Option<HoldFeed> {
    let voiceprint = support_dir.join("voiceprint.json");
    if !stream_enabled() || !client.ready_for(&voiceprint) {
        return None;
    }
    let (stop, rx) = mpsc::channel();
    let fed = Arc::new(AtomicUsize::new(0));
    let (me, count) = (Arc::clone(client), Arc::clone(&fed));
    let thread = std::thread::spawn(move || {
        let borrow = me.gate().begin();
        let pid = feed(&me, &mic, &voiceprint, &rx, &count);
        me.gate().set_loaded(me.worker_pid().is_some());
        drop(borrow);
        pid
    });
    Some(HoldFeed { stop, thread: Some(thread), fed })
}

fn write(worker: &mut WorkerChild, bytes: &[u8]) -> bool {
    worker.stdin.write_all(bytes).and_then(|_| worker.stdin.flush()).is_ok()
}

/// Send every sample after `fed`, in pushes of at most 16000. False when the pipe broke.
fn push_new(worker: &mut WorkerChild, mic: &MicSamples, fed: &AtomicUsize) -> bool {
    loop {
        let from = fed.load(Ordering::Acquire);
        let block = mic.read_from(from, MAX_PUSH);
        if block.is_empty() {
            return true;
        }
        if !write(worker, &request_bytes(Some(OP_PUSH), &block)) {
            return false;
        }
        fed.store(from + block.len(), Ordering::Release);
        if block.len() < MAX_PUSH {
            return true;
        }
    }
}

/// The feeder thread: hold the worker, open the stream and push new samples every 50 ms until
/// told to stop. The worker's pid, or None (the worker is killed) when the stream broke.
fn feed(client: &IsolationClient, mic: &MicSamples, voiceprint: &Path, stop: &Receiver<()>, fed: &AtomicUsize) -> Option<u32> {
    let deadline = Instant::now() + TURN_LIMIT;
    let mut slot = client.acquire_slot(deadline, None).ok()?;
    if let Err(f) = client.ensure_worker(&mut slot, voiceprint, deadline, None) {
        if let Failure::Failed(why, _) = f {
            eprintln!("[leko-voice] isolation stream not started: {why}");
        }
        return None;
    }
    let worker = slot.as_mut()?;
    let pid = worker.child.id();
    let mut ok = write(worker, &OP_START.to_le_bytes());
    while ok {
        // The worker never replies during the hold; any event means it broke.
        ok = push_new(worker, mic, fed) && matches!(worker.events.try_recv(), Err(TryRecvError::Empty));
        if !matches!(stop.recv_timeout(FEED_EVERY), Err(RecvTimeoutError::Timeout)) {
            break;
        }
    }
    if ok {
        return Some(pid);
    }
    eprintln!("[leko-voice] isolation stream broke during the hold; the worker is stopped");
    client.clear(&mut slot);
    None
}

/// Finish this hold's stream for the turn: send the tail of the raw recording `raw`, and the
/// worker calls `end()` and judges the whole turn. `pcm` is the turn after
/// `normalize_quiet_speech` applied `gain`; it gets the isolated audio on MATCH, as from
/// `IsolationClient::isolate`. A quiet turn streams only with `gain_first`. None means the
/// stream was dropped and the caller sends the batch request.
pub fn isolate_streamed(
    client: &IsolationClient,
    feed: HoldFeed,
    pcm: &mut Vec<f32>,
    raw: &[f32],
    gain: f32,
    gain_first: bool,
    cancel: Option<&AtomicBool>,
) -> Option<bool> {
    let borrow = client.gate().begin();
    let result = finish(client, feed, raw, (gain, gain_first), cancel);
    client.gate().set_loaded(client.worker_pid().is_some());
    drop(borrow);
    match result {
        Ok(result) => Some(client.conclude(result, pcm)),
        Err(why) => {
            eprintln!("[leko-voice] isolation stream dropped, batch request instead: {why}");
            None
        }
    }
}

/// The streamed turn's reply, or why the stream was dropped.
fn finish(client: &IsolationClient, feed: HoldFeed, raw: &[f32], (gain, gain_first): (f32, bool), cancel: Option<&AtomicBool>) -> Result<Result<(String, Vec<i16>), Failure>, String> {
    let (fed, pid) = feed.finish().ok_or("the stream broke or never started")?;
    if gain != 1.0 && !gain_first {
        return Err(format!("turn gain is {gain:.4} and gain-first is off"));
    }
    if fed > raw.len() {
        return Err(format!("{fed} samples fed but the recording has {}", raw.len()));
    }
    let deadline = Instant::now() + TURN_LIMIT;
    let mut slot = match client.acquire_slot(deadline, cancel) {
        Ok(slot) => slot,
        Err(f) => return Ok(Err(f)),
    };
    if slot.as_ref().map(|w| w.child.id()) != Some(pid) {
        return Err("the worker changed during the hold".to_string());
    }
    match client.exchange(&mut slot, &end_bytes(&raw[fed..], gain), deadline, cancel) {
        Err(Failure::Failed(why, false)) => Err(format!("worker: {why}")),
        other => Ok(other),
    }
}

/// END with the tail, or for a quiet turn END_GAIN with the gain's bits before the tail.
fn end_bytes(tail: &[f32], gain: f32) -> Vec<u8> {
    if gain == 1.0 {
        return request_bytes(Some(OP_END), tail);
    }
    let mut bytes = [OP_END_GAIN.to_le_bytes(), gain.to_bits().to_le_bytes()].concat();
    bytes.extend(request_bytes(None, tail));
    bytes
}
