//! The last few messages of the talk, so "turn that one off" can be understood. It lives in the
//! running app only, is forgotten after 15 quiet minutes, and is sent only with a message that
//! goes to a picked cloud model.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

/// How many messages are kept, the user's and the app's together.
pub const KEPT_MESSAGES: usize = 6;
/// How long the talk may be quiet before it is forgotten.
pub const QUIET_SECS: u64 = 900;
/// The longest one message is kept.
const LINE_CHARS: usize = 600;

#[derive(Debug, Clone, Default)]
pub struct Talk {
    lines: VecDeque<(&'static str, String)>,
    last: Option<Instant>,
}

/// One line of at most `LINE_CHARS` characters.
fn cut(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(LINE_CHARS).collect()
}

impl Talk {
    fn forget_if_quiet(&mut self, now: Instant) {
        if self.last.is_some_and(|last| now.saturating_duration_since(last) >= Duration::from_secs(QUIET_SECS)) {
            self.lines.clear();
            self.last = None;
        }
    }

    /// Keeps one finished turn: what the user said and what the app answered.
    pub fn note(&mut self, user: &str, reply: Option<&str>, now: Instant) {
        self.forget_if_quiet(now);
        for (who, text) in [("user", Some(user)), ("assistant", reply)] {
            let line = cut(text.unwrap_or_default());
            if !line.is_empty() {
                self.lines.push_back((who, line));
                self.last = Some(now);
            }
        }
        while self.lines.len() > KEPT_MESSAGES {
            self.lines.pop_front();
        }
    }

    /// The talk as it is sent, oldest first; empty after a long quiet time.
    pub fn lines(&mut self, now: Instant) -> Vec<Value> {
        self.forget_if_quiet(now);
        self.lines.iter().map(|(who, text)| json!({"from": who, "text": text})).collect()
    }
}
