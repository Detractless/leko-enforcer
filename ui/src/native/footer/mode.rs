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

    pub fn height(&self) -> f64 { composer_height(self.count(), self.grow) }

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
mod tests {
    use super::*;
    use serde_json::json;

    fn state(n: usize, typed: bool) -> FooterState {
        let options: Vec<_> = (0..n).map(|i| json!({"id": format!("o{i}"), "label": format!("Option {i}"), "mode": if typed && i == n - 1 { "type" } else { "select" }})).collect();
        let mut s = FooterState::default();
        s.on_reply(&json!({"footer": {"node": "q", "options": options}}));
        s
    }

    /// AC-004: "cycling moves one step and wraps both ways"
    #[test]
    fn cycling_moves_one_step_and_wraps_both_ways() {
        let mut s = state(4, false);
        assert!(s.cycle(1) && s.index == 1);
        assert!(s.cycle(-1) && s.index == 0);
        assert!(s.cycle(-1) && s.index == 3, "back from the first wraps to the last");
        assert!(s.cycle(1) && s.index == 0, "forward from the last wraps to the first");
        // A notch moves one option whatever its size; scrolling up goes back.
        assert!(s.wheel(-30.0, false) && s.index == 1);
        assert!(s.wheel(5.0, false) && s.index == 0);
        // A trackpad moves one option per 24 points and keeps the remainder.
        let mut t = state(4, false);
        assert!(!t.wheel(-23.0, true) && t.index == 0, "under 24 points moves nothing");
        assert!(t.wheel(-2.0, true) && t.index == 1, "the remainder adds up to one step");
        assert!(t.wheel(-100.0, true) && t.index == 1, "100 points is four steps and wraps once");
        assert!(t.wheel(30.0, true) && t.index == 0, "the other way goes back");
        // One option or none has nothing to cycle.
        assert!(!state(1, false).cycle(1) && !state(0, false).cycle(1));
        println!("cycling moves one step and wraps both ways: ok");
    }

    /// AC-008: "type mode submits on enter and returns on escape"
    #[test]
    fn type_mode_submits_on_enter_and_returns_on_escape() {
        let mut s = state(3, true);
        assert_eq!(s.activate(0), Action::Send(r#"{"action":"footer_pick","node":"q","id":"o0"}"#.into()));
        let mut s = state(3, true);
        assert_eq!(s.activate(2), Action::EnterType);
        assert!(s.is_typing() && !s.cycle(1), "arrows belong to the input while typing");
        // Escape or the back chevron returns without sending.
        assert!(s.cancel() && !s.is_typing());
        assert!(!s.question.as_ref().unwrap().sent());
        // An empty box sends nothing and stays open.
        assert_eq!(s.activate(2), Action::EnterType);
        assert_eq!(s.submit("   "), None);
        assert!(s.is_typing());
        // Enter or Apply sends one footer_text line and returns.
        let line = s.submit("reddit.com").expect("a line");
        assert_eq!(line, r#"{"action":"footer_text","node":"q","id":"o2","text":"reddit.com"}"#);
        assert!(!s.is_typing());
        assert_eq!(s.submit("again"), None);
        assert_eq!(s.activate(2), Action::Nothing, "the question is answered");
        // Upload asks for the picker; the chosen path goes out once.
        let mut u = state(3, false);
        u.question.as_mut().unwrap().footer.options[1].mode = Mode::Upload;
        assert_eq!(u.activate(1), Action::PickFile(1));
        assert_eq!(u.file(1, "/tmp/a.csv").as_deref(), Some(r#"{"action":"footer_file","node":"q","id":"o1","path":"/tmp/a.csv"}"#));
        assert_eq!(u.file(1, "/tmp/b.csv"), None);
        println!("type mode submits on enter and returns on escape: ok");
    }

    /// Dictated text joins the box with one space and waits when the box is closed.
    #[test]
    fn dictated_text_joins_with_one_space_and_survives_a_new_reply() {
        assert_eq!(join_text("", " hello "), "hello");
        assert_eq!(join_text("fix the ", "bug"), "fix the bug");
        assert_eq!(join_text("typed", "  "), "typed");
        assert_eq!(fill_text("", "Hello there."), "Hello there. ", "one space after, ready for more");
        assert_eq!(fill_text("Hello there. ", "And more."), "Hello there. And more. ", "never two spaces");
        assert_eq!(fill_text("", " "), "");
        let mut s = state(2, false);
        s.add_transcript("one");
        s.add_transcript("two");
        s.show(None);
        s.clear();
        assert_eq!(s.take_pending().as_deref(), Some("one two"));
        assert_eq!(s.take_pending(), None);
    }

    /// AC-011: "a new reply resets the footer and barge in closes type mode"
    #[test]
    fn a_new_reply_resets_the_footer_and_barge_in_closes_type_mode() {
        let mut s = state(4, true);
        s.cycle(2);
        assert_eq!(s.index, 2);
        // A barge-in closes type mode and gives key focus up, but keeps the options.
        s.activate(3);
        assert!(s.is_typing());
        s.barge_in();
        assert!(!s.is_typing() && s.count() == 4 && s.index == 2);
        // A new reply starts on option 1 with a fresh question.
        s.question.as_mut().unwrap().pick(0);
        let fresh = state(3, false).question.unwrap().footer;
        s.show(Some(fresh));
        assert_eq!((s.index, s.count(), s.is_typing()), (0, 3, false));
        assert!(!s.question.as_ref().unwrap().sent());
        // A reply without a footer, or closing the card, keeps the always-on composer without chips.
        s.show(None);
        assert_eq!((s.count(), s.height()), (0, 96.0));
        let mut s = state(4, true);
        assert_eq!(s.height(), 130.0);
        s.activate(3);
        s.clear();
        assert!(s.question.is_none() && !s.is_typing() && s.height() == 96.0);
        assert_eq!(s.submit_composer("hello"), Some(r#"{"action":"footer_text","node":"_composer","id":"_composer","text":"hello"}"#.into()));
        assert_eq!(s.submit_composer("   "), None);
        println!("a new reply resets the footer and barge in closes type mode: ok");
    }

    /// Shift or Option with Return adds a line; plain Return (or keypad Enter) sends.
    #[test]
    fn shift_return_adds_a_line_and_return_sends() {
        assert_eq!((box_key(36, false), box_key(76, false)), (BoxKey::Send, BoxKey::Send));
        assert_eq!((box_key(36, true), box_key(76, true)), (BoxKey::NewLine, BoxKey::NewLine));
        assert_eq!((box_key(53, false), box_key(53, true)), (BoxKey::Leave, BoxKey::Leave));
        assert_eq!((box_key(0, true), box_key(126, false)), (BoxKey::Pass, BoxKey::Pass), "letters and arrows go to the box");
        // The sent text keeps its inner new lines and trims only the ends.
        let mut s = state(0, false);
        let line = s.submit_composer("\n first\nsecond \n").expect("a line");
        assert_eq!(line, r#"{"action":"footer_text","node":"_composer","id":"_composer","text":"first\nsecond"}"#);
        println!("shift return adds a line and return sends: ok");
    }

    /// The box grows one line at a time up to five lines, then stops; the scroll bar takes over.
    #[test]
    fn the_box_grows_with_its_lines_and_stops_at_five() {
        use crate::native::footer::layout::{composer_layout, field_frame, needs_scroll, text_grow, MAX_LINES};
        // No scroll bar exists (so none can flash) until the text passes the fifth line.
        assert!(!(1..=5).any(needs_scroll) && needs_scroll(6) && needs_scroll(9));
        let line_h = 18.0;
        let heights: Vec<f64> = [1, 2, 3, 5, 9].iter().map(|&n| { let mut s = state(0, false); s.grow = text_grow(n, line_h); s.height() }).collect();
        assert_eq!(heights, vec![96.0, 114.0, 132.0, 168.0, 168.0]);
        assert_eq!(text_grow(0, line_h), 0.0, "an empty box is one line tall");
        let mut chips = state(2, false);
        chips.grow = text_grow(MAX_LINES, line_h);
        assert_eq!(chips.height(), 130.0 + 72.0, "the chip row stays on top of the grown box");
        // The text box itself is exactly its lines tall and sits inside the grown box.
        for n in [1, 3, 5] {
            let grow = text_grow(n, line_h);
            let lay = composer_layout(360.0, &[], grow);
            let field = field_frame(lay.field_rect(false), line_h);
            assert_eq!(field.3, n as f64 * line_h, "{n} lines");
            assert!(field.1 >= lay.box_rect.1 && field.1 + field.3 <= lay.box_rect.1 + lay.box_rect.3, "{n} lines fit the box");
        }
        println!("the box grows with its lines and stops at five: ok");
    }
}
