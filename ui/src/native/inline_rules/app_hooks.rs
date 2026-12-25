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

    /// A press anywhere on the card or bar. `inline` is the card piece under it, if any. The search
    /// box, its clear button, the list's own picks and the buttons on a listed rule keep the search
    /// (a pick from a filtered list must still work); any other press ends it, and the next draw
    /// puts the set-aside draft back in the message bar. Ticks live in the picker and stay.
    pub(super) fn press_away(&mut self, inline: Option<Hit>) { self.ctrl.thread.rules.press_away(inline); }

    /// Esc while searching: the first press clears the text, the next one leaves search mode.
    pub(super) fn search_escape(&mut self) {
        if !self.typer.text().is_empty() { self.typer.set_text(""); } else { self.ctrl.thread.rules.end_search(); }
    }
}

impl crate::native::inline_rules::RuleViews {
    /// The decision behind `App::press_away`.
    pub fn press_away(&mut self, inline: Option<Hit>) {
        let keeps = matches!(inline, Some(Hit::Search | Hit::Clear | Hit::Pick(_) | Hit::Custom | Hit::Toggle(_) | Hit::Pencil(_) | Hit::Trash(_) | Hit::Chevron(_)));
        if self.searching && !keeps { self.end_search(); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::inline_rules::View;
    use serde_json::json;

    #[test]
    fn a_click_outside_ends_the_search_and_keeps_the_ticks() {
        let mut rules = crate::native::inline_rules::RuleViews::default();
        rules.from_reply(&json!({ "target_picker": { "kind": "apps", "items": [{ "id": "app:/Arc", "name": "Arc" }, { "id": "app:/Figma", "name": "Figma" }], "chosen": [] } }));
        rules.click(Hit::Search);
        rules.click(Hit::Pick(0));
        rules.set_query("fig");
        rules.click(Hit::Pick(1));
        rules.press_away(Some(Hit::Search));
        assert!(rules.searching, "a press on the search box keeps it");
        rules.press_away(Some(Hit::Pick(1)));
        assert!(rules.searching, "a pick from the filtered list keeps it");
        rules.press_away(None);
        assert!(!rules.searching && rules.query.is_empty(), "a press elsewhere ends it");
        let View::Picker(p) = &rules.view else { panic!("picker") };
        assert!(p.is_checked("app:/Arc") && p.is_checked("app:/Figma"), "every tick stays");
        rules.click(Hit::Search);
        assert!(rules.searching, "the search opens again");
    }
}
