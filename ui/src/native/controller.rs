//! Pill state machine ported from the web pill, plus the stuck hold fixes:
//! a 250 ms button watchdog while a hold is active, a 5 minute hold cap and a
//! 60 second silent thinking limit. Pure logic on a virtual clock in milliseconds.
//! One hold interrupts and talks: a press while she thinks or speaks stops that turn
//! and starts listening at once; letting go within 200 ms only stops.

use super::card_flow::CardFlow;
use super::footer::mode::FooterState;
use super::palette::BarAnimator;
use super::thread::Thread;
use serde_json::Value;

mod thread_actions;
mod remove_check;
mod speech_rest;
mod event_state;

pub const HOLD_CAP_MS: f64 = 300_000.0;
pub const WATCHDOG_MS: f64 = 250.0;
pub const SILENT_THINKING_MS: f64 = 60_000.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Source { Mouse, Hotkey }

#[derive(Clone, Copy, Debug, PartialEq)]
enum Local { ToThinking, StoppedEnd, Rest }

#[derive(Clone, Debug, Default)]
pub struct Controller {
    pub state: String,
    pub timer_text: String,
    pub rule_label: String,
    pub quiet: bool,
    pub bars: BarAnimator,
    pub card: CardFlow,
    pub posts: Vec<String>,
    pub hold_source: Option<Source>,
    pub thread: Thread,
    pub footer: FooterState,
    /// Set by the view while the scroll glides, so frames run until it lands.
    pub scroll_busy: bool,
    /// True when a click on the pill opened the bar: the typing line asks for the caret once.
    /// A bar opened by a spoken message never sets it, so the app in front keeps its keys.
    pub caret_asked: bool,
    /// The add forms sent and not answered yet, oldest first; a form that was left keeps its number.
    pub(crate) form_runs: Vec<u64>,
    local: Option<(f64, Local)>,
    pressed_at: f64,
    local_pressed: bool,
    interrupted: bool,
    last_message_at: f64,
    state_since: f64,
    stale_until: f64,
}

impl Controller {
    pub fn new(quiet: bool) -> Self {
        Controller { state: "idle".into(), quiet, card: CardFlow::new(), ..Default::default() }
    }

    pub(crate) fn post(&mut self, action: &str) { self.posts.push(action.to_string()); }

    pub fn take_posts(&mut self) -> Vec<String> { std::mem::take(&mut self.posts) }
    /// What the pill draws. It rests as soon as speech ends, even while the card stays open.

    pub fn reactive(&self) -> bool { matches!(self.state.as_str(), "listening" | "held" | "speaking") }

    /// True while a press is held: the button watchdog runs only then.
    pub fn hold_active(&self) -> bool { self.local_pressed || self.state == "held" }

    /// True while something moves on screen and needs 30 frames per second.
    pub fn animating(&self) -> bool {
        self.reactive() || self.visual_state() == "speaking" || self.state == "thinking"
            || (self.card.active && self.card.thinking) || self.scroll_busy || self.thread.menu.moving()
    }

    fn rest_state(&self) -> &'static str { if self.quiet && !self.timer_text.is_empty() { "timer" } else { "idle" } }

    fn set_state(&mut self, next: &str, now: f64) {
        self.local = None;
        self.state = next.to_string();
        self.state_since = now;
        if matches!(next, "held" | "listening" | "thinking") { self.footer.barge_in(); }
    }

    fn rest(&mut self, now: f64) { let r = self.rest_state(); self.set_state(r, now); }

    fn stopped_guard(&self) -> bool { self.state == "stopped" && self.local.is_some() }

    fn local_feedback(&mut self, held_for: f64, now: f64) {
        if held_for <= 200.0 { if self.interrupted { self.flash_stopped(now) } else { self.rest(now) } return; }
        self.set_state("listening", now);
        self.local = Some((now + 500.0, Local::ToThinking));
    }

    fn flash_stopped(&mut self, now: f64) {
        self.set_state("stopped", now);
        self.local = Some((now + 1200.0, Local::StoppedEnd));
        self.stale_until = now + 1200.0;
    }

    fn dismiss_card(&mut self, now: f64) {
        let mut p = Vec::new();
        (self.card.dismiss(now, &mut p), self.posts.extend(p), self.thread.clear(), self.footer.clear());
        self.caret_asked = false;
    }

    pub fn release_hold(&mut self, force: bool, now: f64) {
        if force && !self.local_pressed && self.state == "listening" { return; }
        let held_for = now - self.pressed_at;
        let was_pressed = self.local_pressed;
        self.local_pressed = false;
        self.hold_source = None;
        if self.state != "held" && !(self.state == "listening" && was_pressed) { return; }
        if was_pressed {
            self.post(if held_for <= 200.0 { "ptt_cancel" } else { "ptt_end" });
            if held_for <= 200.0 && self.card.active { self.dismiss_card(now); self.post("thread_end"); }
            self.local_feedback(held_for, now);
        } else {
            self.rest(now);
        }
    }

    pub fn pointer_down(&mut self, source: Source, now: f64) {
        let posts = self.hold_plan(now);
        self.hold_source = Some(source);
        for action in posts.iter().filter(|a| **a != "ptt_start") { self.post(action); }
        self.local_pressed = true;
        self.pressed_at = now;
        self.set_state("held", now);
        self.post("ptt_start");
    }

    pub fn pointer_up(&mut self, now: f64) { self.release_hold(false, now); }

    /// A mouse-up anywhere on screen, or the hotkey release.
    pub fn global_up(&mut self, now: f64) { if self.hold_active() { self.release_hold(false, now); } }

    /// Runs every 250 ms during a hold with the real button and key state.
    pub fn watchdog_check(&mut self, mouse_down: bool, hotkey_down: bool, now: f64) {
        if !self.hold_active() { return; }
        let down = match self.hold_source { Some(Source::Hotkey) => hotkey_down, Some(Source::Mouse) => mouse_down, None => mouse_down || hotkey_down };
        if !down { self.release_hold(false, now); }
    }

    /// Escape: the menu first, then the card. Only Enter and Escape are named (see `key_word`).
    pub fn key(&mut self, key: &str, now: f64) {
        if key == "cancel" && self.card.active { self.escape(now); }
    }

    pub fn blur(&mut self, now: f64) {
        if self.hold_active() { self.release_hold(true, now); }
        if self.card.can_dismiss_outside() && !self.card.hovered { self.close_thread(now); }
    }

    /// True only while the small model list (the drop-down) is open: the one thing a click in
    /// another app folds, and the only time the app listens for such clicks.
    pub fn watches_outside(&self) -> bool { self.thread.menu.lists.open == super::model_strip::strip_lists::Open::Models }

    /// A click outside the card folds the small model list and nothing more. Settings and every
    /// page under it stay open; the card stays until its X, Escape, a click on the pill or a
    /// quick hotkey tap closes it.
    pub fn outside_click(&mut self, _now: f64) {
        if self.watches_outside() { self.thread.menu.close(); }
    }

    pub fn close_click(&mut self, now: f64) { self.close_thread(now); }

    pub fn set_card_hover(&mut self, on: bool, now: f64) { let mut p = Vec::new(); self.card.set_hover(on, now, &mut p); self.posts.extend(p); }

    /// One JSON message from leko-voice or from the settings watcher.
    pub fn handle_message(&mut self, event: &Value, now: f64) {
        self.last_message_at = now;
        let kind = event.get("type").and_then(Value::as_str);
        if kind == Some("audio_level") {
            if let Some(level) = event.get("level").and_then(Value::as_f64) { self.bars.set_level(level, now); }
            return;
        }
        if kind == Some("models_needed") { self.models_needed(); return; }
        if kind == Some("model_progress") { self.thread.menu.lists.progress(event); return; }
        // Dictated words for the card's box: kept for it, no bubble, no state change, no post.
        if kind == Some("transcript") {
            if let Some(text) = event.get("text").and_then(Value::as_str) { self.footer.add_transcript(text); }
            return;
        }
        let raw = event.get("state").and_then(Value::as_str).or(kind).unwrap_or("");
        let next = if raw == "grace" { "listening" } else { raw };
        // A hold begun on or right after a stop is a new turn: late thinking, speaking, reply
        // or stopped messages from the stopped turn must not end it or reopen the card.
        if self.local_pressed && now < self.stale_until && matches!(next, "thinking" | "speaking" | "reply_card" | "stop" | "stopped") { return; }
        // A dropped follow-up: its late messages go until the voice answers the new press.
        if self.thread.cancelled {
            let late = matches!(next, "thinking" | "speaking" | "reply_card");
            if late && (self.local_pressed || now < self.stale_until) { return; }
            if late || next == "listening" { self.thread.cancelled = false; }
        }
        self.footer.voice_state_seen(next);
        match next {
            "force_release" => self.release_hold(true, now),
            "outside_click" => self.outside_click(now),
            "reply_card" => self.reply_card(event, now),
            "card_dismiss" => self.dismiss_card(now),
            "thinking" => {
                self.local_pressed = false;
                if self.stopped_guard() { return; }
                self.set_state("thinking", now);
                if let Some(q) = event.get("query").and_then(Value::as_str).filter(|q| !q.is_empty()) {
                    self.next_turn();
                    self.card.open_query(q, event.get("label").and_then(Value::as_str));
                }
            }
            "stop" | "stopped" => { self.local_pressed = false; self.dismiss_card(now); self.flash_stopped(now); }
            "blocked" | "enforced" | "error" => {
                if next != "error" && self.in_use() { return; }
                self.local_pressed = false;
                if next == "error" { self.end_after_error(now); } else { self.dismiss_card(now); self.rule_label = crate::state::rule_flash_text(event); }
                self.set_state(if next == "enforced" { "blocked" } else { next }, now);
                self.local = Some((now + 2200.0, Local::Rest));
            }
            "timer_start" => {
                self.timer_text = event.get("timer").and_then(Value::as_str).unwrap_or("").to_string();
                if self.quiet && (self.state == "idle" || self.state == "timer") { self.set_state("timer", now); }
            }
            "timer_stop" => { self.timer_text.clear(); self.set_state("idle", now); }
            _ => self.voice_state(next, event, now),
        }
    }

    fn voice_state(&mut self, next: &str, event: &Value, now: f64) {
        if next == "held" && !self.local_pressed { return; }
        if self.local_pressed && (self.state == "held" || self.state == "listening") && next == "idle" { return; }
        if self.stopped_guard() && matches!(next, "idle" | "speaking" | "listening") { return; }
        match next {
            "speaking" => { self.local_pressed = false; self.card.on_speaking(now, event); self.set_state("speaking", now); }
            "idle" => { self.local_pressed = false; self.empty_answer(now); self.card.on_idle(now); self.rest(now); }
            "timer" | "listening" | "held" | "stopped" => {
                if next == "timer" { if let Some(t) = event.get("timer").and_then(Value::as_str) { self.timer_text = t.to_string(); } }
                self.set_state(next, now);
            }
            _ => {}
        }
    }

    fn reply_card(&mut self, event: &Value, now: f64) {
        self.local_pressed = false;
        if self.stopped_guard() { return; }
        if self.thread.rules.in_place(event) { self.footer.on_reply(event); self.footer.arm(now); return; }
        if self.state != "speaking" { self.rest(now); }
        let (text, mut columns, mut rows) = crate::card::parse_card_payload(event);
        let (body, md_columns, md_rows) = crate::card::split_markdown_table(&text);
        if rows.is_empty() { columns = md_columns; rows = md_rows; }
        if body.trim().is_empty() && rows.is_empty() {
            if self.card.thinking && !self.thread.turns.is_empty() { self.drop_followup(false); } else { self.dismiss_card(now); }
            return;
        }
        self.footer.on_reply(event);
        self.footer.arm(now);
        if !self.card.thinking { self.next_turn(); }
        let speaking = self.state == "speaking";
        self.card.open(now, event, &body, columns, rows, speaking);
        let turn_id = event.get("turn_id").and_then(Value::as_u64).unwrap_or(0);
        self.thread.land_turn(crate::native::thread::reply_thumbs::reply_ratings::wall_ms(), turn_id);
        self.thread.rules.from_reply(event);
        self.thread.rules.trim_footer(&mut self.footer);
    }

    pub fn next_deadline(&self) -> Option<f64> {
        let cap = self.local_pressed.then_some(self.pressed_at + HOLD_CAP_MS);
        let silent = (self.state == "thinking").then(|| self.last_message_at.max(self.state_since) + SILENT_THINKING_MS);
        [self.local.map(|l| l.0), cap, silent, self.card.next_deadline(), self.footer.deadline()].into_iter().flatten().min_by(f64::total_cmp)
    }

    /// Fires every timer due by `t`, each at its own time, in order.
    pub fn advance(&mut self, t: f64) {
        for _ in 0..100_000 {
            let Some(at) = self.next_deadline().filter(|at| *at <= t) else { return };
            if let Some((when, kind)) = self.local.filter(|l| l.0 == at) {
                self.local = None;
                match kind {
                    Local::ToThinking => { if self.state == "listening" { self.set_state("thinking", when); } }
                    Local::StoppedEnd => { if self.state == "stopped" { self.rest(when); } }
                    Local::Rest => self.rest(when),
                }
            } else if self.local_pressed && self.pressed_at + HOLD_CAP_MS == at {
                self.release_hold(false, at);
            } else if self.state == "thinking" && self.last_message_at.max(self.state_since) + SILENT_THINKING_MS == at {
                self.local_pressed = false;
                self.end_after_error(at);
                self.set_state("error", at);
                self.local = Some((at + 2200.0, Local::Rest));
            } else if self.footer.deadline() == Some(at) {
                self.footer.clear();
            } else {
                let mut p = Vec::new();
                self.card.fire_due(at, &mut p);
                self.posts.extend(p);
                self.idle_close(at);
            }
        }
    }
}

/// The pill's name for a key, or "" for keys it leaves alone. Arrows stay unnamed so they move
/// the caret in the text box instead of being caught.
pub fn key_word(code: u16) -> &'static str {
    match code { 36 | 76 => "commit", 53 => "cancel", _ => "" }
}

#[cfg(test)]
#[test]
fn a_click_elsewhere_folds_only_the_model_list_and_is_watched_only_then() {
    use super::model_strip::strip_lists::{ModelChoice, Open};
    let mut c = Controller::new(false);
    c.click_down(0.0);
    let list = serde_json::json!({"chosenModel": "instant", "modelTools": ["claude", "codex"]});
    c.thread.menu.lists.follow(ModelChoice::from_value(&list));
    assert!(!c.watches_outside(), "nothing open: not watched");
    c.model_toggle();
    assert!(c.watches_outside());
    c.outside_click(1.0);
    assert!(c.thread.menu.lists.open == Open::Folded && !c.watches_outside(), "the list folds and the watch ends");
    c.menu_toggle();
    c.outside_click(2.0);
    assert!(c.thread.menu.lists.open == Open::Menu && !c.watches_outside(), "Settings stays and is not watched");
}

#[cfg(test)]
#[test]
fn arrow_keys_reach_the_text_box() {
    assert_eq!((key_word(36), key_word(76), key_word(53)), ("commit", "commit", "cancel"));
    assert!([123u16, 124, 125, 126].iter().all(|&c| key_word(c).is_empty()), "left, right, down, up pass through");
}
