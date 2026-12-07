//! Client side of the isolation worker's replies: a reader thread turns each stdout line (and the
//! isolated samples after a verdict line) into an [`Event`], and [`wait_event`] waits for the next
//! one under the turn's deadline while checking cancel every 20 ms.

use std::io::{BufRead, BufReader};
use std::process::ChildStdout;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use crate::dictation::worker_main::MAX_SAMPLES;

/// Today's limit for one isolation check, spawn included.
pub const TURN_LIMIT: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_millis(20);

/// What the worker said.
pub enum Event {
    Ready,
    Turn { line: String, audio: Vec<i16> },
    /// The worker could not judge this turn but is still running.
    Refused(String),
    /// The worker died or broke the protocol.
    Broken(String),
}

/// Why a turn got no verdict.
pub enum Failure {
    Cancelled,
    /// Reason, and whether the child must be killed.
    Failed(String, bool),
}

/// The value of `key=` in a reply line.
pub fn field<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    line.split_whitespace().find_map(|kv| kv.strip_prefix(key)?.strip_prefix('='))
}

/// One reply line, plus its samples after a verdict line.
pub fn read_event(r: &mut impl BufRead) -> Event {
    let mut line = String::new();
    match r.read_line(&mut line) {
        Ok(0) => return Event::Broken("worker exited".to_string()),
        Err(e) => return Event::Broken(format!("read reply: {e}")),
        Ok(_) => {}
    }
    let line = line.trim_end().to_string();
    if let Some(why) = line.strip_prefix("ERROR ") {
        return Event::Refused(why.to_string());
    }
    if line.starts_with("READY ") {
        return Event::Ready;
    }
    if !line.starts_with("MATCH ") && !line.starts_with("REJECT ") {
        return Event::Broken(format!("bad reply line: {line}"));
    }
    let n = field(&line, "audio").and_then(|v| v.parse::<u32>().ok()).filter(|n| *n <= MAX_SAMPLES);
    let Some(n) = n else { return Event::Broken(format!("bad reply line: {line}")) };
    let mut raw = vec![0u8; n as usize * 2];
    if let Err(e) = r.read_exact(&mut raw) {
        return Event::Broken(format!("reply audio cut short: {e}"));
    }
    let audio = raw.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
    Event::Turn { line, audio }
}

/// Reader thread body: forwards events until the worker breaks or the client hangs up.
pub fn read_events(stdout: ChildStdout, tx: Sender<Event>) {
    let mut r = BufReader::new(stdout);
    loop {
        let ev = read_event(&mut r);
        let last = matches!(ev, Event::Broken(_));
        if tx.send(ev).is_err() || last {
            return;
        }
    }
}

pub fn cancelled(cancel: Option<&AtomicBool>) -> bool {
    cancel.is_some_and(|c| c.load(Ordering::Relaxed))
}

/// Next event before `deadline`, checking `cancel` every 20 ms.
pub fn wait_event(events: &Receiver<Event>, deadline: Instant, cancel: Option<&AtomicBool>) -> Result<Event, Failure> {
    loop {
        if cancelled(cancel) {
            return Err(Failure::Cancelled);
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(Failure::Failed(format!("timed out ({} s)", TURN_LIMIT.as_secs()), true));
        }
        match events.recv_timeout(left.min(POLL)) {
            Ok(ev) => return Ok(ev),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Err(Failure::Failed("worker exited".to_string(), true)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reply_lines_become_events() {
        let mut ok = &b"MATCH rms=0.1 ratio=0.9 audio=2 compute_ms=1.0 reads=1\n\x01\x00\xff\xff"[..];
        assert!(matches!(read_event(&mut ok), Event::Turn { audio, .. } if audio == vec![1, -1]));
        let mut short = &b"MATCH rms=0.1 ratio=0.9 audio=3 compute_ms=1.0 reads=1\n\x01\x00"[..];
        assert!(matches!(read_event(&mut short), Event::Broken(_)));
        let mut refused = &b"ERROR voiceprint.json: bad\n"[..];
        assert!(matches!(read_event(&mut refused), Event::Refused(w) if w == "voiceprint.json: bad"));
        let mut junk = &b"hello\n"[..];
        assert!(matches!(read_event(&mut junk), Event::Broken(_)));
        assert!(matches!(read_event(&mut &b""[..]), Event::Broken(_)));
    }
}
