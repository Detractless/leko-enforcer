//! The controller's thread steps: earlier turns kept or dropped, the close paths with
//! `stop` and `thread_end`, and the three corner menu rows. A child module of the
//! controller, so it reaches the controller's private state.

use super::Controller;
use crate::native::thread::corner_menu::COPIED_MS;
use crate::native::thread::hold_rule::{self, Phase};

impl Controller {
    /// Keeps the card's turn as an earlier turn and blanks the card for the next one.
    pub(super) fn archive_turn(&mut self) {
        if self.card.has_reply() { self.thread.turns.push(self.card.take_turn()); }
        self.card.query.clear();
        self.card.has_query = false;
    }

    /// A new turn is about to open on the card: counts it and archives the finished one.
    pub(super) fn next_turn(&mut self) {
        if !self.card.thinking { self.thread.serial += 1; if self.card.active { self.archive_turn(); } }
    }

    /// The unanswered follow-up goes; the turn before it comes back on the card.
    pub(super) fn drop_followup(&mut self, remember: bool) {
        if let Some(previous) = self.thread.turns.pop_last() { self.card.restore_turn(previous); }
        self.thread.cancelled = remember;
    }

    /// The voice went idle while a question still waits: there is no answer. A follow-up
    /// bubble goes and the thread stays as it was; a lone first question closes the card.
    pub(super) fn empty_answer(&mut self, now: f64) {
        if !self.card.thinking || self.state != "thinking" { return; }
        if self.thread.turns.is_empty() { self.end_after_error(now); } else { self.drop_followup(false); }
    }

    /// A press decided by the hold rule: returns the actions to post, `ptt_start` last.
    pub(super) fn hold_plan(&mut self, now: f64) -> &'static [&'static str] {
        let busy = self.state == "thinking" || self.state == "speaking";
        let phase = hold_rule::phase(self.card.active, self.card.thinking, self.thread.turns.len());
        let plan = hold_rule::plan(phase, busy);
        self.thread.menu.close();
        self.card.pause_idle();
        if plan.clear_thread { self.dismiss_card(now); }
        if plan.silence { self.card.silence(now); }
        if plan.drop_followup { self.drop_followup(true); }
        self.interrupted = busy;
        if busy || phase != Phase::NoCard { self.stale_until = now + 1200.0; }
        plan.posts
    }

    /// Closes the card and clears the thread: `stop` first when the voice is busy, then
    /// `thread_end`. The one end of every close path except an error.
    pub fn close_thread(&mut self, now: f64) {
        let busy = self.state == "speaking" || self.state == "thinking" || self.card.speaking;
        let was_open = self.card.active;
        self.dismiss_card(now);
        if busy { self.local_pressed = false; self.flash_stopped(now); self.post("stop"); }
        if was_open { self.post("thread_end"); }
    }

    /// A left press on the robot. In move mode it starts a drag. Otherwise it opens the card, empty
    /// with the composer showing when there is no turn yet, or closes it. It never starts dictation.
    pub fn click_down(&mut self, now: f64) {
        if self.move_mode { self.post("move_start"); return; }
        if self.card.active { self.close_thread(now); return; }
        self.thread.menu.close();
        self.card.fading = false;
        self.card.active = true;
        self.card.generation += 1;
    }

    /// The voice reported an error: the card goes and the voice resets its context quietly.
    pub(super) fn end_after_error(&mut self, now: f64) {
        let was_open = self.card.active;
        self.dismiss_card(now);
        if was_open { self.post("thread_end"); }
    }

    /// The finished idle timer: close unless a hold or a new turn has started since.
    pub(super) fn idle_close(&mut self, now: f64) {
        if !std::mem::take(&mut self.card.idle_fired) { return; }
        if self.hold_active() || matches!(self.state.as_str(), "held" | "listening" | "thinking" | "speaking") { return; }
        self.close_thread(now);
    }

    /// The plain text of the newest reply, if there is one to copy.
    pub fn last_reply_text(&self) -> Option<String> {
        let turn = if self.card.has_reply() { Some(self.card.take_turn()) } else { self.thread.turns.last().cloned() };
        turn.map(|t| t.plain_text()).filter(|text| !text.trim().is_empty())
    }

    pub fn menu_toggle(&mut self) {
        if !self.card.active { return; }
        if self.thread.menu.open { self.thread.menu.close(); } else { self.thread.menu.open = true; }
    }

    /// A click on the card body or outside the menu closes only the menu.
    pub fn close_menu(&mut self) { self.thread.menu.close(); }

    /// Esc: the menu first, then the card.
    pub fn escape(&mut self, now: f64) {
        if self.thread.menu.open { self.thread.menu.close(); } else if self.card.active { self.close_thread(now); }
    }

    /// A click on menu row `row`: 0 mute, 1 copy, 2 move.
    pub fn menu_row(&mut self, row: usize, now: f64) {
        match row {
            0 => {
                self.thread.menu.muted = !self.thread.menu.muted;
                let muted = self.thread.menu.muted;
                self.post(if muted { "mute_on" } else { "mute_off" });
                if muted && (self.state == "speaking" || self.card.speaking) { self.card.silence(now); self.card.arm_idle(now); self.rest(now); }
            }
            1 => {
                if self.last_reply_text().is_none() { return; }
                self.post("card_copy");
                self.thread.menu.copied_until = Some(now + COPIED_MS);
            }
            2 => {
                self.close_thread(now);
                self.local_pressed = false;
                self.rest(now);
                self.toggle_move(false);
            }
            _ => {}
        }
    }

    /// The copied label's end: the menu closes.
    pub(super) fn copied_over(&mut self) { self.thread.menu.close(); }
}
