//! Reply card flow ported from the web pill: word or letter reveal, the 30 s idle close,
//! hover pause and the dismiss fade. Pure logic on a virtual clock in milliseconds.

use super::reveal::tokens::{timings_of, tokenize};
pub use super::reveal::tokens::{token_weight, Token};
use super::thread::turns::Turn;
use serde_json::Value;

pub const QUERY_PREVIEW_CHARS: usize = 105;
/// A finished reply card closes itself after this long unused; the pointer on the card pauses it.
pub const IDLE_CLOSE_MS: f64 = 30_000.0;

/// The idle close delay. A debug pill may shorten it with `LEKO_PILL_IDLE_MS`, nothing else can.
fn idle_close_ms() -> f64 {
    if std::env::var("LEKO_PILL_DEBUG").as_deref() != Ok("1") { return IDLE_CLOSE_MS; }
    std::env::var("LEKO_PILL_IDLE_MS").ok().and_then(|v| v.parse().ok()).unwrap_or(IDLE_CLOSE_MS)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CardFlow {
    pub active: bool,
    pub fading: bool,
    pub hovered: bool,
    pub speaking: bool,
    pub text_done: bool,
    pub speech_done: bool,
    pub hold_spoken: bool,
    pub thinking: bool,
    pub has_query: bool,
    pub query: String,
    pub query_expanded: bool,
    pub label: Option<String>,
    pub tokens: Vec<Token>,
    pub idx: usize,
    pub letter_mode: bool,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    /// Set when the idle close fires; the controller takes it and closes the thread.
    pub idle_fired: bool,
    pub generation: u64,
    raw_text: String,
    deadlines: Vec<f64>,
    base_idx: usize,
    stream_at: Option<f64>,
    start_at: Option<f64>,
    grace_at: Option<f64>,
    collapse_at: Option<f64>,
    fade_at: Option<f64>,
}

impl CardFlow {
    pub fn new() -> Self {
        CardFlow { text_done: true, speech_done: true, ..Default::default() }
    }

    pub fn visible(&self) -> bool { self.active || self.fading }
    pub fn can_dismiss_outside(&self) -> bool { self.active && self.speech_done && self.text_done }

    pub fn body(&self) -> String {
        match &self.label {
            Some(label) => label.clone(),
            None => self.tokens[..self.idx.min(self.tokens.len())].iter().map(|t| t.text.as_str()).collect(),
        }
    }

    pub fn query_long(&self) -> bool { self.query.chars().count() > QUERY_PREVIEW_CHARS }

    /// Query bubble text as shown: cut at 105 characters with an ellipsis unless expanded.
    pub fn query_display(&self) -> String {
        if self.query_long() && !self.query_expanded {
            let cut: String = self.query.chars().take(QUERY_PREVIEW_CHARS).collect();
            format!("{cut}…")
        } else {
            self.query.clone()
        }
    }

    pub fn toggle_query(&mut self) {
        if self.query_long() { self.query_expanded = !self.query_expanded; self.generation += 1; }
    }

    fn set_query(&mut self, value: &str, keep_expanded: bool) {
        self.query_expanded = keep_expanded && self.query_expanded && value.chars().count() > QUERY_PREVIEW_CHARS;
        self.query = value.to_string();
    }

    fn clear_timers(&mut self) {
        (self.collapse_at, self.grace_at, self.stream_at, self.start_at) = (None, None, None, None);
    }

    /// Starts the idle close once the reply is finished and the pointer is off the card.
    pub fn arm_idle(&mut self, now: f64) {
        if self.can_dismiss_outside() && !self.hovered { self.collapse_at = Some(now + idle_close_ms()); }
    }

    /// A press or a menu action: the idle close waits until the reply finishes again.
    pub fn pause_idle(&mut self) { self.collapse_at = None; }

    fn resolve_word_starts(&self, rem: &[Token], started: f64, dur: f64, timings: &[f64]) -> Vec<f64> {
        if !timings.is_empty() && self.idx == 0 {
            return (0..rem.len()).map(|i| {
                if timings.len() == rem.len() { return started + timings[i]; }
                let frac = if rem.len() > 1 { i as f64 / (rem.len() - 1) as f64 } else { 0.0 };
                let src = frac * (timings.len() - 1) as f64;
                let lo = src.floor() as usize;
                let hi = (lo + 1).min(timings.len() - 1);
                started + timings[lo] + (timings[hi] - timings[lo]) * (src - lo as f64)
            }).collect();
        }
        let total: f64 = rem.iter().map(|t| t.weight).sum();
        let total = if total > 0.0 { total } else { 1.0 };
        let target = if dur > 0.0 { dur.max(250.0) } else { total * 48.0 };
        let mut acc = 0.0;
        rem.iter().map(|tok| { let ms = (acc / total) * target; acc += tok.weight; started + ms }).collect()
    }

    fn resolve_deadlines(&mut self, rem: Vec<Token>, started: f64, dur: f64, timings: &[f64]) -> Vec<f64> {
        let starts = self.resolve_word_starts(&rem, started, dur, timings);
        if !self.letter_mode || self.idx != 0 { return starts; }
        let mut chars = Vec::new();
        let mut deadlines = Vec::new();
        for i in 0..rem.len() {
            let w_start = starts[i];
            let w_end = if i + 1 < rem.len() {
                (w_start + 25.0).max(starts[i + 1])
            } else {
                (w_start + 90f64.max(rem[i].text.chars().count() as f64 * 42.0)).max(started + dur)
            };
            let parts: Vec<char> = rem[i].text.chars().collect();
            for (c, ch) in parts.iter().enumerate() {
                chars.push(Token { text: ch.to_string(), weight: 1.0 });
                deadlines.push(w_start + (c as f64 / parts.len().max(1) as f64) * (w_end - w_start));
            }
        }
        self.tokens = chars;
        deadlines
    }

    fn start_token_stream(&mut self, now: f64, dur: f64, timings: &[f64]) {
        self.start_at = None;
        self.stream_at = None;
        if self.idx >= self.tokens.len() {
            self.text_done = true;
            self.arm_idle(now);
            return;
        }
        let rem = self.tokens[self.idx..].to_vec();
        self.deadlines = self.resolve_deadlines(rem, now, dur, timings);
        self.base_idx = self.idx;
        self.stream_tick(now);
    }

    fn stream_tick(&mut self, now: f64) {
        self.stream_at = None;
        if !self.active { return; }
        while self.idx < self.tokens.len() && self.deadlines[self.idx - self.base_idx] <= now + 4.0 {
            self.idx += 1;
        }
        if self.idx >= self.tokens.len() {
            self.text_done = true;
            self.arm_idle(now);
            return;
        }
        let wait = (self.deadlines[self.idx - self.base_idx] - now).round().max(8.0);
        self.stream_at = Some(now + wait);
    }

    fn stream_text(&mut self, now: f64, text: &str, dur: f64, timings: &[f64], mode: Option<&str>) {
        self.stream_at = None;
        self.start_at = None;
        self.raw_text = text.to_string();
        self.letter_mode = mode == Some("letter");
        self.tokens = tokenize(text);
        self.idx = 0;
        if self.tokens.is_empty() { self.text_done = true; return; }
        self.text_done = false;
        if dur > 0.0 || !timings.is_empty() { self.start_token_stream(now, dur, timings); return; }
        self.start_at = Some(now + 20.0);
    }

    fn finish_streaming(&mut self, now: f64) {
        self.start_at = None;
        if self.text_done { return; }
        if self.idx >= self.tokens.len() { self.text_done = true; return; }
        let per = if self.letter_mode { 12.0 } else { 45.0 };
        self.start_token_stream(now, (((self.tokens.len() - self.idx) as f64) * per).min(260.0), &[]);
    }

    pub fn open_query(&mut self, query: &str, label: Option<&str>) {
        let updating = self.thinking;
        self.fade_at = None;
        self.fading = false;
        self.clear_timers();
        self.active = true;
        self.speaking = false;
        self.speech_done = false;
        self.set_query(query, updating);
        self.thinking = true;
        self.has_query = true;
        self.label = Some(label.filter(|l| !l.is_empty()).unwrap_or("Thinking...").to_string());
        self.columns.clear();
        self.rows.clear();
        self.generation += 1;
    }

    /// Opens a reply card. `columns` and `rows` come from the payload or a Markdown table.
    pub fn open(&mut self, now: f64, event: &Value, text: &str, columns: Vec<String>, rows: Vec<Vec<String>>, state_speaking: bool) {
        self.fade_at = None;
        self.fading = false;
        self.clear_timers();
        self.active = true;
        self.speaking = state_speaking;
        self.speech_done = false;
        self.hold_spoken = state_speaking;
        self.thinking = false;
        self.label = None;
        let q = event.get("query").and_then(Value::as_str).filter(|q| !q.is_empty())
            .map(str::to_string).unwrap_or_else(|| self.query.clone());
        self.has_query = !q.is_empty();
        if self.has_query { let same = q == self.query; self.set_query(&q, same); }
        let dur = event.get("duration_ms").and_then(Value::as_f64).unwrap_or(0.0);
        let mode = event.get("reveal_mode").and_then(Value::as_str);
        self.stream_text(now, text, dur, &timings_of(event), mode);
        self.columns = columns;
        self.rows = rows;
        self.generation += 1;
        if !self.speaking { self.grace_at = Some(now + 400.0); }
    }

    /// Forgets the whole reply on the card, so a later open starts empty.
    pub fn reset_reply(&mut self) { (self.query.clear(), self.raw_text.clear(), self.tokens.clear(), self.idx = 0, self.label = None, self.columns.clear(), self.rows.clear()); }

    pub fn dismiss(&mut self, now: f64, posts: &mut Vec<String>) {
        if !self.active { return; }
        let animate = self.hold_spoken && self.speech_done;
        self.clear_timers();
        (self.active, self.hovered, self.speaking, self.hold_spoken) = (false, false, false, false);
        (self.text_done, self.speech_done, self.thinking, self.has_query) = (true, true, false, false);
        self.generation += 1;
        if !animate { self.reset_reply(); posts.push("card_dismiss".into()); return; }
        self.fading = true;
        self.fade_at = Some(now + 300.0);
    }

    pub fn set_hover(&mut self, on: bool, now: f64, posts: &mut Vec<String>) {
        if self.hovered == on { return; }
        self.hovered = on;
        if on {
            self.collapse_at = None;
            posts.push("card_hover_on".into());
        } else {
            posts.push("card_hover_off".into());
            self.arm_idle(now);
        }
    }

    /// The reply text as sent, once a reply is on the card (not while it is thinking).
    pub fn reply_text(&self) -> Option<&str> {
        (self.active && !self.thinking && !self.raw_text.trim().is_empty()).then_some(self.raw_text.as_str())
    }

    /// True when the card shows reply text or a table.
    pub fn has_reply(&self) -> bool { self.active && !self.thinking && (!self.raw_text.trim().is_empty() || !self.rows.is_empty()) }

    /// The turn on the card, to keep it as an earlier turn.
    pub fn take_turn(&self) -> Turn {
        Turn { query: self.query.clone(), reply: self.raw_text.clone(), columns: self.columns.clone(), rows: self.rows.clone(), ..Turn::default() }
    }

    /// Shows an earlier turn again, finished and silent.
    pub fn restore_turn(&mut self, turn: Turn) {
        self.clear_timers();
        (self.active, self.fading, self.speaking, self.hold_spoken, self.thinking) = (true, false, false, false, false);
        (self.text_done, self.speech_done, self.letter_mode, self.label) = (true, true, false, None);
        self.has_query = !turn.query.is_empty();
        self.query_expanded = false;
        self.query = turn.query;
        self.tokens = tokenize(&turn.reply);
        self.idx = self.tokens.len();
        self.raw_text = turn.reply;
        (self.columns, self.rows) = (turn.columns, turn.rows);
        self.generation += 1;
    }

    /// The voice was silenced: no more speech, and the words still to come finish within 260 ms.
    pub fn silence(&mut self, now: f64) {
        self.grace_at = None;
        self.collapse_at = None;
        if !self.active { return; }
        (self.speaking, self.hold_spoken) = (false, false);
        self.speech_done = true;
        self.finish_streaming(now);
    }

    pub fn on_speaking(&mut self, now: f64, event: &Value) {
        self.grace_at = None;
        if !self.active { return; }
        self.speaking = true;
        self.speech_done = false;
        self.hold_spoken = true;
        self.collapse_at = None;
        if let Some(mode) = event.get("reveal_mode").and_then(Value::as_str) { self.letter_mode = mode == "letter"; }
        if self.idx == 0 && !self.raw_text.is_empty() { self.tokens = tokenize(&self.raw_text); }
        let dur = event.get("duration_ms").and_then(Value::as_f64).unwrap_or(0.0);
        let timings = timings_of(event);
        if !self.text_done && (self.stream_at.is_none() || dur > 0.0 || !timings.is_empty()) {
            self.start_token_stream(now, dur, &timings);
        }
    }

    pub fn on_idle(&mut self, now: f64) {
        self.grace_at = None;
        if !self.active { return; }
        self.speaking = false;
        self.speech_done = true;
        if self.hold_spoken || self.stream_at.is_none() { self.finish_streaming(now); } // an unspoken reply with a reading time keeps its pace
        self.arm_idle(now);
    }

    pub fn next_deadline(&self) -> Option<f64> {
        [self.stream_at, self.start_at, self.grace_at, self.collapse_at, self.fade_at]
            .into_iter().flatten().min_by(f64::total_cmp)
    }

    /// Fires the earliest due timer at its own time. Returns false when nothing is due by `t`.
    pub fn fire_due(&mut self, t: f64, posts: &mut Vec<String>) -> bool {
        let Some(at) = self.next_deadline().filter(|at| *at <= t) else { return false };
        if self.stream_at == Some(at) {
            self.stream_tick(at);
        } else if self.start_at == Some(at) {
            self.start_at = None;
            if self.active && !self.text_done && self.stream_at.is_none() { self.start_token_stream(at, 0.0, &[]); }
        } else if self.grace_at == Some(at) {
            self.grace_at = None;
            self.speech_done = true;
            self.arm_idle(at);
        } else if self.collapse_at == Some(at) {
            self.collapse_at = None;
            if !self.hovered { self.idle_fired = true; }
        } else if self.fade_at == Some(at) {
            self.fade_at = None;
            if !std::mem::take(&mut self.fading) { return true; } // reopened during the fade
            self.reset_reply();
            self.generation += 1;
            posts.push("card_dismiss".into());
        }
        true
    }
}
