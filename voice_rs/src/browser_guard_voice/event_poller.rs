//! Finds the guard events Maeve has not spoken yet. It remembers the last spoken id in memory
//! only, skips events that were already old when voice started, and never writes the file.

use std::path::{Path, PathBuf};

use leko_core::enforcement::browser_guard::guard_files::events_after;
use leko_core::enforcement::browser_guard::guard_speech::event_line;

/// Events older than this at startup are not replayed.
pub const REPLAY_WINDOW_MS: i64 = 60_000;

pub struct EventPoller {
    path: PathBuf,
    last_spoken_id: u64,
}

impl EventPoller {
    /// Marks every event older than the replay window as already spoken.
    pub fn new(path: &Path, now_ms: i64) -> Self {
        let last_spoken_id = events_after(path, 0)
            .iter()
            .filter(|event| now_ms.saturating_sub(event.at_ms) > REPLAY_WINDOW_MS)
            .map(|event| event.id)
            .max()
            .unwrap_or(0);
        Self { path: path.to_path_buf(), last_spoken_id }
    }

    /// The spoken lines for events not spoken yet, oldest first. Each event comes out once.
    pub fn poll(&mut self) -> Vec<String> {
        let mut lines = Vec::new();
        for event in events_after(&self.path, self.last_spoken_id) {
            self.last_spoken_id = self.last_spoken_id.max(event.id);
            lines.push(event_line(&event));
        }
        lines
    }
}
