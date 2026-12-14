//! The pill app's reaction to a press on a rule card, and the inline search mode. This file is a
//! child module of `native/app.rs`, so it reaches the app's own state. The one composer field
//! types into the card's search box: its words are set aside and its echo hidden on entry, the
//! typed text is mirrored into the filter on every key, and both come back on exit.

use super::*;
use crate::native::emit_line;
use crate::native::inline_rules::{Act, Hit};

impl App {
    /// A press on a card piece.
    pub(super) fn inline_click(&mut self, hit: Hit) {
        match self.ctrl.thread.rules.click(hit) {
            Act::Send(line) => emit_line(&line),
            Act::Search => self.focus_search(),
            Act::ClearSearch => { self.typer.set_text(""); self.focus_search(); }
            Act::Redraw | Act::Leave | Act::None => {}
        }
    }

    fn focus_search(&mut self) {
        if !self.typer.is_open() { return; }
        panel::allow_key_focus(true);
        self.typer.focus(&self.panel.window);
    }

    /// Brings the composer in line with the card's search state. Called on every draw.
    pub(super) fn search_sync(&mut self) {
        let rules = &mut self.ctrl.thread.rules;
        if !self.typer.is_open() {
            (rules.stash, rules.searching) = (None, false);
            return;
        }
        match (rules.searching, rules.stash.is_some()) {
            (true, false) => {
                rules.stash = Some(self.typer.text());
                self.typer.set_text("");
                self.typer.set_echo(false);
                self.focus_search();
            }
            (false, true) => {
                let draft = rules.stash.take().unwrap_or_default();
                self.typer.set_text(&draft);
                self.typer.set_echo(true);
            }
            (true, true) => {
                let typed = self.typer.text();
                let rev = rules.rev;
                rules.set_query(typed.trim());
                // The card was drawn with the old filter: draw again now (the second pass is stable).
                if rules.rev != rev { self.refresh(); }
            }
            (false, false) => {}
        }
    }

    /// Return while searching sends no turn. In the picker the typed words become a checked custom
    /// target when nothing matches.
    pub(super) fn search_submit(&mut self) {
        let typed = self.typer.text();
        let rules = &mut self.ctrl.thread.rules;
        rules.set_query(typed.trim());
        if rules.submit_search() { self.typer.set_text(""); }
    }

    /// Esc while searching: the first press clears the text, the next one leaves search mode.
    pub(super) fn search_escape(&mut self) {
        if !self.typer.text().is_empty() { self.typer.set_text(""); } else { self.ctrl.thread.rules.end_search(); }
    }
}
