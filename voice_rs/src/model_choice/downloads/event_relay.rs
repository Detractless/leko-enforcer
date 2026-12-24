//! Turns the worker's progress lines into `model_progress` events for the bar: whole percent only,
//! at most 4 a second, and one last event that says how the download ended.

use std::io::{BufRead, BufReader, Read};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

const GAP: Duration = Duration::from_millis(250);

/// The percent event.
pub fn progress_event(id: &str, percent: u64) -> Value {
    json!({ "type": "model_progress", "id": id, "percent": percent })
}

/// The last event of a download: ready, stopped, no_space, offline, failed or unavailable.
pub fn end_event(id: &str, status: &str) -> Value {
    json!({ "type": "model_progress", "id": id, "status": status })
}

/// How a worker ended, from its exit code. `stopped` is true when the voice service asked it to stop.
pub fn status_of(code: Option<i32>, stopped: bool) -> &'static str {
    if stopped { return "stopped"; }
    match code { Some(0) => "ready", Some(3) => "no_space", Some(4) => "offline", Some(6) => "stopped", _ => "failed" }
}

/// Reads progress lines until the worker closes its output. A line that is not progress is ignored.
pub fn relay(output: impl Read, id: &str, emit: &dyn Fn(Value)) {
    let mut last_sent: Option<(Instant, u64)> = None;
    for line in BufReader::new(output).lines().map_while(Result::ok) {
        let Some(percent) = serde_json::from_str::<Value>(&line).ok().and_then(|v| v.get("percent")?.as_u64()) else { continue };
        let percent = percent.min(100);
        let due = match last_sent { None => true, Some((at, p)) => p != percent && at.elapsed() >= GAP };
        if due {
            emit(progress_event(id, percent));
            last_sent = Some((Instant::now(), percent));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_exit_code_has_one_status() {
        assert_eq!([0, 3, 4, 5, 6, 9].map(|c| status_of(Some(c), false)), ["ready", "no_space", "offline", "failed", "stopped", "failed"]);
        assert_eq!(status_of(None, false), "failed");
        assert_eq!(status_of(None, true), "stopped");
    }
}
