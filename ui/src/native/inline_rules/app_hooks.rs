//! The pill app's reaction to a press on the inline Rule Form or Rules Table. This file is a
//! child module of `native/app.rs`, so it reaches the app's own state. A field press sends the
//! field-jump action; a row press highlights the row and loads its allowed actions as live
//! composer chips. Nothing here runs on a timer.

use super::*;
use crate::native::emit_line;
use crate::native::inline_rules::Hit;

impl App {
    /// A press on an inline piece.
    pub(super) fn inline_click(&mut self, hit: Hit) {
        let rules = &mut self.ctrl.thread.rules;
        match hit {
            Hit::Field(slot) => {
                let Some(line) = rules.jump_line(slot) else { return };
                rules.activate(slot);
                emit_line(&line);
            }
            Hit::Row(i) => {
                rules.select(i);
                let chips = rules.row_chips(i);
                self.ctrl.footer.show(chips);
            }
        }
    }
}
