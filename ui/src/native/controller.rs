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
    pub hovered: bool,
    pub move_mode: bool,
    pub keyboard_move: bool,
    pub bars: BarAnimator,
    pub card: CardFlow,
    pub posts: Vec<String>,
    pub hold_source: Option<Source>,
    pub thread: Thread,
    pub footer: FooterState,
    /// Set by the view while the scroll glides, so frames run until it lands.
    pub scroll_busy: bool,
    local: Option<(f64, Local)>,
    pressed_at: f64,
    local_pressed: bool,
    interrupted: bool,
    last_message_at: f64,
    state_since: f64,
    stale_until: f64,
}

/// Pill size for one visual state: (width, height).
pub fn pill_size(state: &str, hovered: bool, move_mode: bool) -> (f64, f64) {
    if move_mode { return (112.0, 30.0); }
    match state {
        "idle" if hovered => (72.0, 24.0),
        "timer" => (68.0, 24.0),
        "blocked" | "error" => (92.0, 28.0),
        "listening" | "held" | "speaking" | "stopped" => (112.0, 30.0),
        "thinking" => (82.0, 28.0),
        _ => (54.0, 16.0),
    }
}

impl Controller {
    pub fn new(quiet: bool) -> Self {
        Controller { state: "idle".into(), quiet, card: CardFlow::new(), ..Default::default() }
    }

    fn post(&mut self, action: &str) { self.posts.push(action.to_string()); }

    pub fn take_posts(&mut self) -> Vec<String> { std::mem::take(&mut self.posts) }
    /// What the pill draws. It rests as soon as speech ends, even while the card stays open.

    pub fn reactive(&self) -> bool { matches!(self.state.as_str(), "listening" | "held" | "speaking") }

    pub fn bar_count(&self) -> usize {
        if self.move_mode { return 0; }
        if matches!(self.visual_state(), "listening" | "held" | "speaking" | "stopped") { 7 } else { 0 }
    }

    pub fn dash(&self) -> bool { self.move_mode || self.visual_state() == "idle" }

    pub fn label(&self) -> String {
        if self.move_mode { return String::new(); }
        match self.state.as_str() {
            "timer" => self.timer_text.clone(),
            "blocked" => self.rule_label.clone(),
            "error" => "Error".into(),
            _ => String::new(),
        }
    }

    pub fn size(&self) -> (f64, f64) { pill_size(self.visual_state(), self.hovered, self.move_mode) }

    /// True while a press is held: the button watchdog runs only then.
    pub fn hold_active(&self) -> bool { self.local_pressed || self.state == "held" }

    /// True while something moves on screen and needs 30 frames per second.
    pub fn animating(&self) -> bool {
        self.reactive() || self.visual_state() == "speaking" || self.state == "thinking"
            || self.move_mode || (self.card.active && self.card.thinking) || self.scroll_busy
    }

    fn rest_state(&self) -> &'static str { if self.quiet && !self.timer_text.is_empty() { "timer" } else { "idle" } }

    fn set_state(&mut self, next: &str, now: f64) {
        self.local = None;
        self.state = next.to_string();
        self.state_since = now;
        if matches!(next, "held" | "listening" | "thinking") { self.footer.barge_in(); }
        if self.move_mode && matches!(next, "held" | "listening" | "thinking" | "speaking") {
            self.post(if self.keyboard_move { "move_key_interrupt" } else { "move_toggle" });
            self.move_mode = false;
            self.keyboard_move = false;
        }
    }

    fn rest(&mut self, now: f64) { let r = self.rest_state(); self.set_state(r, now); }

    fn voice_busy(&self) -> bool { (self.state != "idle" && self.state != "timer") || self.card.active }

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
        if self.move_mode { if source == Source::Mouse { self.post("move_start"); } return; }
        let posts = self.hold_plan(now);
        self.hold_source = Some(source);
        for action in posts.iter().filter(|a| **a != "ptt_start") { self.post(action); }
        self.local_pressed = true;
        self.pressed_at = now;
        self.set_state("held", now);
        self.post("ptt_start");
    }

    pub fn pointer_up(&mut self, now: f64) {
        if self.move_mode { self.post("move_end") } else { self.release_hold(false, now) }
    }

    /// A mouse-up anywhere on screen, or the hotkey release.
    pub fn global_up(&mut self, now: f64) { if self.hold_active() { self.release_hold(false, now); } }

    /// Runs every 250 ms during a hold with the real button and key state.
    pub fn watchdog_check(&mut self, mouse_down: bool, hotkey_down: bool, now: f64) {
        if !self.hold_active() { return; }
        let down = match self.hold_source { Some(Source::Hotkey) => hotkey_down, Some(Source::Mouse) => mouse_down, None => mouse_down || hotkey_down };
        if !down { self.release_hold(false, now); }
    }

    pub fn right_click(&mut self) {
        if !(self.keyboard_move || (self.voice_busy() && !self.move_mode)) { self.toggle_move(false); }
    }

    pub fn keyboard_move_shortcut(&mut self) {
        if !(self.move_mode || self.voice_busy()) { self.toggle_move(true); }
    }

    fn toggle_move(&mut self, keyboard: bool) {
        self.move_mode = !self.move_mode;
        self.keyboard_move = keyboard && self.move_mode;
        self.post(if self.keyboard_move { "move_keyboard_start" } else { "move_toggle" });
    }

    /// Arrow keys, Return and Escape. `key` is left, right, up, down, commit or cancel.
    pub fn key(&mut self, key: &str, now: f64) {
        if self.keyboard_move {
            self.post(&format!("move_key_{key}"));
            if key == "commit" || key == "cancel" { self.keyboard_move = false; self.move_mode = false; }
        }
        if key == "cancel" && self.card.active { self.escape(now); }
    }

    pub fn blur(&mut self, now: f64) {
        if self.keyboard_move {
            self.keyboard_move = false;
            self.move_mode = false;
            self.post("move_key_interrupt");
        }
        if self.hold_active() { self.release_hold(true, now); }
        if self.card.can_dismiss_outside() && !self.card.hovered { self.close_thread(now); }
    }

    /// A click outside the card: the open menu closes first, then the card on the next one.
    pub fn outside_click(&mut self, now: f64) {
        if self.keyboard_move { self.blur(now); return; }
        if self.thread.menu.open { self.thread.menu.close(); } else { self.close_thread(now); }
    }

    pub fn close_click(&mut self, now: f64) { self.close_thread(now); }

    pub fn set_card_hover(&mut self, on: bool, now: f64) { let mut p = Vec::new(); self.card.set_hover(on, now, &mut p); self.posts.extend(p); }

    pub fn set_hover(&mut self, on: bool) {
        if self.hovered != on { self.hovered = on; self.post(if on { "hover_on" } else { "hover_off" }); }
    }

    /// One JSON message from leko-voice or from the settings watcher.
    pub fn handle_message(&mut self, event: &Value, now: f64) {
        self.last_message_at = now;
        let kind = event.get("type").and_then(Value::as_str);
        if kind == Some("audio_level") {
            if let Some(level) = event.get("level").and_then(Value::as_f64) { self.bars.set_level(level, now); }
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
        if matches!(next, "thinking" | "speaking" | "idle" | "stop" | "stopped") { self.footer.dictating = false; }
        match next {
            "force_release" => self.release_hold(true, now),
            "outside_click" => { if self.card.can_dismiss_outside() { self.dismiss_card(now); } }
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
            "hover_on" | "hover_off" => self.hovered = next == "hover_on",
            "stop" | "stopped" => { self.local_pressed = false; self.dismiss_card(now); self.flash_stopped(now); }
            "blocked" | "enforced" | "error" => {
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
        if matches!(next, "thinking" | "speaking" | "idle" | "stop" | "stopped") { self.footer.dictating = false; }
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
        if self.state != "speaking" { self.rest(now); }
        let (text, mut columns, mut rows) = crate::card::parse_card_payload(event);
        let (body, md_columns, md_rows) = crate::card::split_markdown_table(&text);
        if rows.is_empty() { columns = md_columns; rows = md_rows; }
        if body.trim().is_empty() && rows.is_empty() {
            if self.card.thinking && !self.thread.turns.is_empty() { self.drop_followup(false); } else { self.dismiss_card(now); }
            return;
        }
        self.thread.menu.close();
        self.footer.on_reply(event);
        if !self.card.thinking { self.next_turn(); }
        if self.move_mode { self.move_mode = false; self.keyboard_move = false; self.post("move_toggle"); }
        let speaking = self.state == "speaking";
        self.card.open(now, event, &body, columns, rows, speaking);
    }

    pub fn next_deadline(&self) -> Option<f64> {
        let cap = self.local_pressed.then_some(self.pressed_at + HOLD_CAP_MS);
        let silent = (self.state == "thinking").then(|| self.last_message_at.max(self.state_since) + SILENT_THINKING_MS);
        [self.local.map(|l| l.0), cap, silent, self.card.next_deadline(), self.thread.menu.copied_until].into_iter().flatten().min_by(f64::total_cmp)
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
            } else if self.thread.menu.copied_until == Some(at) {
                self.copied_over();
            } else if self.local_pressed && self.pressed_at + HOLD_CAP_MS == at {
                self.release_hold(false, at);
            } else if self.state == "thinking" && self.last_message_at.max(self.state_since) + SILENT_THINKING_MS == at {
                self.local_pressed = false;
                self.end_after_error(at);
                self.set_state("error", at);
                self.local = Some((at + 2200.0, Local::Rest));
            } else {
                let mut p = Vec::new();
                self.card.fire_due(at, &mut p);
                self.posts.extend(p);
                self.idle_close(at);
            }
        }
    }
}
