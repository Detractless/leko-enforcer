//! What the footer is doing: which option shows, whether the type input is open, and how a
//! click, key, wheel or new reply changes that. Pure state; the window glue calls it.

use super::layout::composer_height;
use super::payload::{Choice, Footer, Mode, Question};

/// Trackpad points that move the footer by one option.
pub const WHEEL_STEP: f64 = 24.0;

/// What a click or Enter on an option asks the window to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// Write this line to leko-voice.
    Send(String),
    /// The type input opened for this option.
    EnterType,
    /// Open the file picker for this option.
    PickFile(usize),
    Nothing,
}

#[derive(Clone, Debug, Default)]
pub struct FooterState {
    pub question: Option<Question>,
    /// The option the label cell shows.
    pub index: usize,
    /// The option whose text input is open.
    pub typing: Option<usize>,
    /// True while the composer mic button is dictating.
    pub dictating: bool,
    /// A card mic press the voice has not answered with `listening` yet.
    pub dictate_pending: bool,
    /// Dictated words waiting for the input box to open. They survive `show` and `clear`.
    pub pending_text: String,
    /// Extra height for typed lines past the first (`layout::text_grow`), set by the window.
    pub grow: f64,
    /// Set by the window each draw: a live target picker hides the chip row.
    pub flat: bool,
    /// The model strip's height plus any open list, set by the window each draw.
    pub top: f64,
    /// Set by the window each draw: the bar shows the settings look, which has no typing line.
    pub settings: bool,
    wheel: f64,
}

/// What a key press does while the composer box is open.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BoxKey {
    /// Plain Return or Enter: send the box.
    Send,
    /// Shift or Option with Return: the box adds a new line itself.
    NewLine,
    /// Escape: leave the box, keeping its text.
    Leave,
    /// Any other key goes to the box untouched.
    Pass,
}

/// The composer's rule for key `code`. `newline_mod` is true while Shift or Option is held.
pub fn box_key(code: u16, newline_mod: bool) -> BoxKey {
    match code {
        36 | 76 if newline_mod => BoxKey::NewLine,
        36 | 76 => BoxKey::Send,
        53 => BoxKey::Leave,
        _ => BoxKey::Pass,
    }
}

/// `added` appended to `typed`, joined by one space. Blank pieces change nothing.
pub fn join_text(typed: &str, added: &str) -> String {
    let (typed, added) = (typed.trim_end(), added.trim());
    if added.is_empty() { typed.to_string() } else if typed.is_empty() { added.to_string() } else { format!("{typed} {added}") }
}

/// What the box holds after dictation: the words joined on, then one space, so the next words
/// (spoken or typed) start clean. An empty result stays empty.
pub fn fill_text(typed: &str, added: &str) -> String {
    let joined = join_text(typed, added);
    if joined.is_empty() { joined } else { format!("{joined} ") }
}

impl FooterState {
    pub fn count(&self) -> usize { self.options().len() }

    pub fn height(&self) -> f64 { composer_height(self.count(), self.grow + self.top) }

    pub fn is_typing(&self) -> bool { self.typing.is_some() }

    pub fn current(&self) -> Option<&Choice> { self.question.as_ref()?.footer.options.get(self.index) }

    /// The chips of the live question. While `flat` (a rule card draws its own list and bar) the
    /// footer shows no chip row and no chevrons.
    pub fn options(&self) -> &[Choice] {
        self.question.as_ref().filter(|_| !self.flat).map_or(&[], |q| &q.footer.options)
    }

    /// A new reply: a new question that starts on option 1, with type mode closed.
    pub fn show(&mut self, footer: Option<Footer>) {
        let pending_text = std::mem::take(&mut self.pending_text);
        *self = FooterState { question: footer.map(Question::new), pending_text, ..FooterState::default() };
    }

    /// A dictated transcript: kept until the input box is open to take it.
    pub fn add_transcript(&mut self, text: &str) { self.pending_text = join_text(&self.pending_text, text); }

    /// The waiting dictated text, if any, handed over once.
    pub fn take_pending(&mut self) -> Option<String> {
        (!self.pending_text.is_empty()).then(|| std::mem::take(&mut self.pending_text))
    }

    /// A `reply_card` event: shows its footer. A broken footer shows the card without one and logs one line.
    pub fn on_reply(&mut self, event: &serde_json::Value) {
        match super::payload::parse(event) {
            super::payload::Parsed::Shown(f) => self.show(Some(f)),
            super::payload::Parsed::Absent => self.show(None),
            super::payload::Parsed::Broken(why) => { eprintln!("[leko-pill] footer ignored: {why}"); self.show(None); }
        }
    }

    /// Starts the shown question's clock at `now` ms (its buttons run out `ttl_s` later).
    pub fn arm(&mut self, now: f64) { if let Some(q) = self.question.as_mut() { q.arm(now); } }

    /// When the shown buttons run out, in ms; None when they never do.
    pub fn deadline(&self) -> Option<f64> { self.question.as_ref()?.deadline() }

    /// The card closed.
    pub fn clear(&mut self) { self.show(None); }

    /// A barge-in or a new spoken turn: type mode closes, the options stay.
    pub fn barge_in(&mut self) { self.typing = None; }

    /// Moves `delta` options and wraps both ways. Does nothing in type mode or with one option.
    pub fn cycle(&mut self, delta: i64) -> bool {
        let n = self.count() as i64;
        if n < 2 || self.typing.is_some() { return false; }
        self.index = (self.index as i64 + delta).rem_euclid(n) as usize;
        true
    }

    /// A wheel event. A notch moves one option; a trackpad moves one per `WHEEL_STEP` points.
    pub fn wheel(&mut self, dy: f64, precise: bool) -> bool {
        if !precise { return dy != 0.0 && self.cycle(if dy > 0.0 { -1 } else { 1 }); }
        self.wheel += dy;
        let steps = (self.wheel / WHEEL_STEP).trunc();
        self.wheel -= steps * WHEEL_STEP;
        steps != 0.0 && self.cycle(-(steps as i64))
    }

    /// Click or Enter on option `i`.
    pub fn activate(&mut self, i: usize) -> Action {
        let Some(question) = self.question.as_mut().filter(|q| !q.sent()) else { return Action::Nothing };
        match question.footer.options.get(i).map(|o| o.mode) {
            Some(Mode::Select | Mode::Say) => question.pick(i).map_or(Action::Nothing, Action::Send),
            Some(Mode::Type) => { self.typing = Some(i); Action::EnterType }
            Some(Mode::Upload) => Action::PickFile(i),
            None => Action::Nothing,
        }
    }

    /// Enter or Apply in type mode. Empty text sends nothing and stays open.
    pub fn submit(&mut self, text: &str) -> Option<String> {
        let i = self.typing?;
        let line = self.question.as_mut()?.text(i, text)?;
        self.typing = None;
        Some(line)
    }

    /// A voice state reached the pill. Until the voice answers a card mic press with `listening`,
    /// a late idle, thinking or stop from the turn before is stale and keeps the mic on, so the
    /// second click still sends `ptt_fill`. An error always turns the mic off.
    pub fn voice_state_seen(&mut self, state: &str) {
        match state {
            "listening" => self.dictate_pending = false,
            "error" => (self.dictating, self.dictate_pending) = (false, false),
            "thinking" | "speaking" | "idle" | "stop" | "stopped" if !self.dictate_pending => self.dictating = false,
            _ => {}
        }
    }

    /// Always-on composer send: uses the open `type` option if present, otherwise `_composer`.
    pub fn submit_composer(&mut self, text: &str) -> Option<String> {
        let trimmed = text.trim();
        if trimmed.is_empty() { return None; }
        self.dictating = false;
        if let Some(q) = self.question.as_mut().filter(|q| !q.sent()) {
            if let Some(i) = q.footer.options.iter().position(|o| o.mode == Mode::Type) {
                self.typing = None;
                return q.text(i, trimmed);
            }
        }
        Some(serde_json::json!({"action": "footer_text", "node": "_composer", "id": "_composer", "text": trimmed}).to_string())
    }

    /// Escape or the back chevron in type mode: back to the options, nothing sent.
    pub fn cancel(&mut self) -> bool { self.typing.take().is_some() }

    /// A file was chosen for option `i`.
    pub fn file(&mut self, i: usize, path: &str) -> Option<String> { self.question.as_mut()?.file(i, path) }
}

#[cfg(test)]
#[path = "../model_strip/strip_mode_tests.rs"]
mod tests;
