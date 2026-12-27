//! The controller's thread steps: earlier turns kept or dropped, the close paths with
//! `stop` and `thread_end`, and the corner menu row. A child module of the
//! controller, so it reaches the controller's private state.

use super::Controller;
use crate::native::model_strip::strip_lists::{Open, Page, BACK_ROW};
use crate::native::settings_pages::add_model::form::form_fields::Way;
use crate::native::settings_pages::one_model::link_open;
use crate::native::settings_pages::page_rows::Action;
use crate::native::thread::corner_menu::Hot;
use crate::native::thread::hold_rule::{self, Phase};
use crate::native::thread::reply_thumbs::reply_ratings;

impl Controller {
    /// Keeps the card's turn as an earlier turn and blanks the card for the next one.
    pub(super) fn archive_turn(&mut self) {
        if self.card.has_reply() { self.thread.archive(self.card.take_turn()); }
        self.card.query.clear();
        self.card.has_query = false;
    }

    /// A new turn is about to open on the card: counts it and archives the finished one.
    pub(super) fn next_turn(&mut self) {
        if !self.card.thinking { self.thread.serial += 1; if self.card.active { self.archive_turn(); } }
    }

    /// The unanswered follow-up goes; the turn before it comes back on the card.
    pub(super) fn drop_followup(&mut self, remember: bool) {
        if let Some(previous) = self.thread.unarchive() { self.card.restore_turn(previous); }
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

    /// A left click on the pill, once the mouse is released without a drag. It opens the card, empty
    /// with the composer showing when there is no turn yet, or closes it. It never starts dictation.
    pub fn click_down(&mut self, now: f64) {
        if self.card.active { self.close_thread(now); return; }
        self.thread.menu.close();
        if std::mem::take(&mut self.card.fading) { self.card.reset_reply(); }
        self.card.active = true;
        self.card.generation += 1;
        self.caret_asked = true;
    }

    /// The voice reported an error: the card goes and the voice resets its context quietly.
    pub(super) fn end_after_error(&mut self, now: f64) {
        let was_open = self.card.active;
        self.dismiss_card(now);
        if was_open { self.post("thread_end"); }
    }

    /// The finished idle timer no longer closes anything: an open card stays until the user
    /// closes it. This only clears the timer's mark so it cannot pile up.
    pub(super) fn idle_close(&mut self, _now: f64) {
        self.card.idle_fired = false;
    }

    /// The plain text of the newest reply, if there is one to copy.
    pub fn last_reply_text(&self) -> Option<String> {
        let turn = if self.card.has_reply() { Some(self.card.take_turn()) } else { self.thread.turns.last().cloned() };
        turn.map(|t| t.plain_text()).filter(|text| !text.trim().is_empty())
    }

    /// Opens the menu inside the bar, or folds it when it is the open list.
    pub fn menu_toggle(&mut self) { self.toggle_list(Open::Menu); }

    /// A hold gone all the way round: the menu opens and stays open. A right-click never opens it.
    pub fn open_menu(&mut self) { if self.thread.menu.lists.open != Open::Menu { self.menu_toggle(); } }

    /// The bar's hold, checked at every redraw with the pointer at `at` and the button `down` or up.
    /// A hold gone all the way round opens the menu; on an open page it shuts every page instead,
    /// once (the hold is spent), so holding on opens nothing again.
    pub fn hold_tick(&mut self, now: f64, at: (f64, f64), down: bool) {
        self.form_poll();
        self.browse_poll(now);
        self.thread.menu.lists.one_tick(now);
        if !self.thread.menu.hold.step(now, at, down) { return; }
        if self.thread.menu.lists.settings() { self.thread.menu.close(); } else { self.open_menu(); }
    }

    /// Sizes the bar for this draw: what sits above the typing line, and whether it shows the
    /// settings look. That look has no typing line, so typed lines add no height to it.
    pub fn fit_bar(&mut self) {
        (self.footer.top, self.footer.settings) = (self.thread.menu.top_h(), self.thread.menu.lists.settings());
        if self.footer.settings { self.footer.grow = 0.0; }
    }

    /// The model button: open the model list inside the bar, or fold it.
    pub fn model_toggle(&mut self) { self.toggle_list(Open::Models); }

    fn toggle_list(&mut self, list: Open) {
        if !self.card.active { return; }
        self.thread.menu.hot = Hot::None;
        self.thread.menu.lists.toggle(list);
        if self.thread.menu.lists.page == Page::Models { self.post("check_models"); }
    }

    /// The "Models" row: the Models page opens on top of Settings and the voice looks again.
    pub(super) fn open_models_page(&mut self) {
        self.thread.menu.hot = Hot::None;
        self.thread.menu.lists.show_models_page();
        self.post("check_models");
    }

    /// The voice found no model ready (`models_needed`): the Models page opens. It is never an error state.
    pub fn models_needed(&mut self) { if self.card.active { self.open_models_page(); } }

    /// Return on a typed message with no model ready: nothing is sent, the text stays and the
    /// Models page opens. False when a model is ready and the message goes as usual.
    pub fn send_needs_models(&mut self) -> bool {
        let none = self.thread.menu.lists.choice().none_ready();
        if none { self.models_needed(); }
        none
    }

    /// Esc: the Models page steps back to Settings first; then the menu shuts; then the card closes.
    pub fn escape_step(&mut self) -> bool {
        if self.thread.menu.lists.one.armed.take().is_some() { return true; } // "Sure?" only turns back into "Remove"
        let back = self.thread.menu.lists.back();
        if back { self.thread.menu.hot = Hot::None; }
        back
    }

    /// A thumb click under block `block` (earlier turns first, the card's turn last): toggles
    /// that reply's rating and returns the line to save.
    pub fn rate(&mut self, block: usize, up: bool) -> Option<String> {
        let live = self.card.has_reply().then(|| self.card.take_turn());
        reply_ratings::rate(&mut self.thread, live, block, up, reply_ratings::wall_ms())
    }

    /// A press on the card body: it folds the open list and nothing more.
    pub fn close_menu(&mut self) { self.thread.menu.close(); }

    /// A press on the bar's empty top row folds an open model list; an open page ignores it
    /// (only a hold shuts a page from there).
    pub fn bar_click(&mut self) { if !self.thread.menu.lists.settings() { self.thread.menu.close(); } }

    /// Esc: the menu first, then the card.
    pub fn escape(&mut self, now: f64) {
        if self.escape_step() { return; }
        if self.thread.menu.is_open() { self.thread.menu.close(); } else if self.card.active { self.close_thread(now); }
    }

    /// A click on row `row` of the open list. In the model list it picks that model and sends its
    /// word; on the Settings page the row list says what the row does.
    pub fn menu_row(&mut self, row: usize, now: f64) {
        if now < self.thread.menu.lists.one.quiet_until { return; } // just after "Remove": a double click reaches nothing
        match self.thread.menu.lists.open {
            Open::Models => { if let Some(word) = self.thread.menu.lists.pick(row) { self.post(word); } }
            Open::Menu if row == BACK_ROW => { if !self.thread.menu.lists.back() { self.thread.menu.close(); } self.thread.menu.hot = Hot::None; }
            Open::Menu => match self.thread.menu.lists.page_action(row) {
                Some(Action::Mute) => self.mute_tap(now),
                Some(Action::Exit) => self.exit_tap(now),
                Some(Action::TimeStyle) => self.time_style_tap(),
                Some(Action::Models) => self.open_models_page(),
                Some(Action::Entry(i)) => { if let Some(word) = self.thread.menu.lists.tap_entry(i) { self.post(&word); } }
                Some(Action::AddModel) => { self.thread.menu.hot = Hot::None; self.thread.menu.lists.show_add_page(); }
                Some(Action::AddEntry(i)) => { if let Some(word) = self.thread.menu.lists.tap_add(i) { self.thread.menu.hot = Hot::None; self.post(&word); } }
                Some(Action::AddKey) => { self.thread.menu.hot = Hot::Row(0); self.thread.menu.lists.open_form(Way::Key); }
                Some(Action::AddTool) => { self.thread.menu.hot = Hot::None; self.thread.menu.lists.open_form(Way::Tool); }
                Some(Action::AddHub) => { self.thread.menu.hot = Hot::None; self.thread.menu.lists.open_browse(now); }
                Some(Action::AddFile) => { self.thread.menu.hot = Hot::None; self.thread.menu.lists.open_form(Way::File); }
                Some(Action::FormRow(i)) => self.form_tap(i),
                Some(a @ (Action::Retry | Action::Hit(_) | Action::Add)) => self.browse_tap(a, now),
                Some(Action::OpenPage) => { let e = self.thread.menu.lists.one_entry(); if let Some(url) = e.and_then(|e| link_open::hub_page(&e.about.repo)) { link_open::open_url(&url); } }
                Some(a @ (Action::Reveal | Action::CopyLink)) => self.file_tap(a, now),
                Some(Action::Remove) => self.remove_tap(now),
                _ => {}
            },
            Open::Folded => {}
        }
    }

    /// A right-click, with the row under it if any: on a model row (of the Models page or of the
    /// bar's own list) it opens that model's page and sends nothing; anywhere else it does nothing.
    pub fn right_click(&mut self, row: Option<usize>) {
        let lists = &mut self.thread.menu.lists;
        if row.is_some_and(|i| lists.open_one(i) || lists.open_listed(i)) { self.thread.menu.hot = Hot::None; }
    }

    /// "Remove" on a model's page: the first tap asks "Sure?", the second sends one word for the
    /// page's model and goes back to the Models page.
    /// The last ready and shown model is not removed.
    fn remove_tap(&mut self, now: f64) {
        let lists = &mut self.thread.menu.lists;
        if lists.remove_dimmed() { return; }
        if !self.sure_tap(now) { return; }
        let lists = &mut self.thread.menu.lists;
        let Some(id) = lists.leave_one(now) else { return };
        self.thread.menu.hot = Hot::None;
        self.post(&format!("remove_model_{id}"));
    }

    /// "Exit": the page and the bar shut and the pill shows, on the path Esc uses (`stop` when a
    /// reply still runs, then `thread_end`). The app keeps running; a second tap sends nothing.
    fn exit_tap(&mut self, now: f64) {
        if !self.card.active { return; }
        self.thread.menu.close();
        self.close_thread(now);
    }

    /// "Time style": the row steps to the next choice, one word goes out and the page stays open.
    /// The voice saves it whole, so the next answer uses it with no restart.
    fn time_style_tap(&mut self) {
        let next = self.thread.menu.time_style.next();
        self.thread.menu.time_style = next;
        self.post(next.word());
    }

    /// "Voice": the row flips between "On" and "Off", one word goes out and the page stays open.
    fn mute_tap(&mut self, now: f64) {
        self.thread.menu.muted = !self.thread.menu.muted;
        let muted = self.thread.menu.muted;
        self.post(if muted { "mute_on" } else { "mute_off" });
        if muted && (self.state == "speaking" || self.card.speaking) { self.card.silence(now); self.card.arm_idle(now); self.rest(now); }
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use serde_json::json;

    fn table(news_on: bool) -> Value {
        json!({ "rows": [
            { "id": "rule-001", "name": "News", "enabled": news_on, "sealed": false },
            { "id": "rule-002", "name": "Video", "enabled": true, "sealed": false } ] })
    }

    /// A rule toggle while the list is being spoken: the voice sends only the fresh list with
    /// `in_place`. The list stays on the open card, the speech look goes on, nothing is filed away.
    #[test]
    fn a_rule_toggle_keeps_the_rules_list_open_with_the_fresh_rows() {
        let mut c = Controller::new(false);
        c.handle_message(&json!({"type": "state", "state": "thinking", "query": "What rules do I have?"}), 1000.0);
        let list = json!({"type": "reply_card", "text": "Here are the 2 rules you've set up so far.", "rules_table": table(true)});
        c.handle_message(&list, 1100.0);
        c.handle_message(&json!({"type": "state", "state": "speaking"}), 1150.0);
        assert_eq!(c.thread.rules.report()["kind"], "viewer", "the list is showing");
        let (turns, rev) = (c.thread.turns.len(), c.thread.rules.rev);

        c.handle_message(&json!({"type": "reply_card", "text": "", "rules_table": table(false), "in_place": true}), 2100.0);
        c.advance(2300.0);
        assert_eq!((c.state.as_str(), c.card.speaking), ("speaking", true), "the speech goes on");
        assert!(c.take_posts().iter().all(|p| p != "stop" && p != "hush"), "nothing stops the speech");

        c.handle_message(&json!({"type": "state", "state": "idle"}), 4000.0);
        c.advance(4100.0);
        assert!(c.card.active, "the card stays open");
        assert_eq!(c.thread.rules.report()["kind"], "viewer", "the list is still on the card");
        assert!(c.thread.rules.rev > rev, "the fresh rows were swapped in");
        assert_eq!(c.thread.turns.len(), turns, "nothing was filed away as an earlier turn");
        assert_eq!(c.state, "idle", "the pill rests when the speech ends");
    }
}
