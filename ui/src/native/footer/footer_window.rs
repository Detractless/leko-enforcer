//! The composer's glue on the app: keeps the always-on input aligned without stealing focus,
//! routes chip clicks, mic dictation toggles, and circular send actions to `leko-voice`.

use super::*;
use crate::native::{emit, emit_line};
use crate::native::card_layers::ENTER_RISE;
use crate::native::footer::layout::{composer_layout, field_rise, wants_hand, ComposerHit, BODY_FONT_PT};
use crate::native::footer::mode::{fill_text, Action};
use crate::native::footer::upload_panel;

impl App {
    /// Draws the composer and keeps the passive input aligned with it.
    pub(super) fn sync_footer(&mut self, visible: bool, entering: bool, now: f64) {
        if visible {
            let has_text = !self.typer.text().trim().is_empty() || !self.ctrl.footer.pending_text.is_empty();
            self.card.render_footer(&self.ctrl.footer, self.palette, has_text, now);
            if let Some(cell) = self.card.footer.input {
                let at = (self.card.card_x + cell.0, self.card.card_y + cell.1, cell.2, cell.3);
                if !self.typer.is_open() {
                    let above = self.card_win.is_some_and(|c| c.1 < self.slot.1);
                    let rise = field_rise(entering, above, ENTER_RISE);
                    self.typer.open(&self.panel.window, self.win.3, at, self.palette, BODY_FONT_PT + 1.5, false, rise);
                } else {
                    self.typer.set_frame(self.win.3, at);
                }
                self.typer.set_placeholder(if self.ctrl.footer.dictating { "Listening\u{2026}" } else { "Type a message..." });
                self.take_dictation();
            }
        } else if self.typer.is_open() {
            self.typer.close(&self.panel.window);
            self.ctrl.footer.dictating = false;
            panel::allow_key_focus(false);
            self.panel.resign();
        }
    }

    /// Dictated words waiting in the footer go into the open box (space-joined, one space after),
    /// and the box takes focus with the caret at the end.
    fn take_dictation(&mut self) {
        let Some(words) = self.ctrl.footer.take_pending() else { return };
        self.typer.set_text(&fill_text(&self.typer.text(), &words));
        self.ctrl.footer.dictating = false;
        panel::allow_key_focus(true);
        self.typer.focus(&self.panel.window);
    }

    /// A press on the composer area at footer-local `(x, y)`. Returns false when the press goes
    /// on to the text field itself, so macOS places the caret, selects words and drags.
    pub(super) fn footer_click(&mut self, x: f64, y: f64, _now: f64) -> bool {
        let labels: Vec<&str> = self.ctrl.footer.options().iter().map(|o| o.label.as_str()).collect();
        let lay = composer_layout(CARD_W, &labels);
        let hit = lay.hit(x, y);
        if hit != ComposerHit::Input { self.blur_box(); }
        match hit {
            ComposerHit::Chip(i) => self.footer_pick(i),
            ComposerHit::Send => self.footer_submit(),
            ComposerHit::Mic => {
                self.ctrl.footer.dictating = !self.ctrl.footer.dictating;
                // Stopping the card mic fills the box instead of sending (the hotkey still sends).
                emit(if self.ctrl.footer.dictating { "ptt_start" } else { "ptt_fill" });
            }
            ComposerHit::Input if self.typer.is_open() && lay.on_field(x, y, self.typer.line_h(), self.ctrl.footer.dictating) => {
                panel::allow_key_focus(true);
                self.panel.window.makeKeyWindow();
                return false;
            }
            ComposerHit::Input => {
                panel::allow_key_focus(true);
                self.typer.focus(&self.panel.window);
            }
            ComposerHit::None => {}
        }
        true
    }

    /// A press anywhere but the box: focus leaves the box (its text stays) and keys go back.
    pub(super) fn blur_box(&mut self) {
        if !self.typer.blur(&self.panel.window) { return; }
        panel::allow_key_focus(false);
        self.panel.resign();
    }

    /// Whether the pointer at footer-local `(x, y)` is over a button (chip, send, mic).
    pub(super) fn footer_hand(&self, x: f64, y: f64) -> bool {
        let labels: Vec<&str> = self.ctrl.footer.options().iter().map(|o| o.label.as_str()).collect();
        wants_hand(&composer_layout(CARD_W, &labels).hit(x, y))
    }

    fn footer_pick(&mut self, i: usize) {
        match self.ctrl.footer.activate(i) {
            Action::Send(line) => emit_line(&line),
            Action::PickFile(i) => {
                let Some(path) = upload_panel::pick_file() else { return };
                if let Some(line) = self.ctrl.footer.file(i, &path.to_string_lossy()) { emit_line(&line); }
            }
            Action::EnterType => {
                panel::allow_key_focus(true);
                self.typer.focus(&self.panel.window);
            }
            Action::Nothing => {}
        }
    }

    fn footer_submit(&mut self) {
        let text = self.typer.text();
        if let Some(line) = self.ctrl.footer.submit_composer(&text) {
            self.typer.set_text("");
            emit_line(&line);
        }
    }

    /// A key press (key code). Handles Enter to send and Escape to unfocus the composer.
    pub(super) fn footer_key(&mut self, code: u16) -> bool {
        if !self.ctrl.card.visible() || !self.typer.is_open() { return false; }
        match code {
            36 | 76 => { self.footer_submit(); true }
            53 => {
                panel::allow_key_focus(false);
                self.panel.resign();
                true
            }
            _ => false,
        }
    }

    /// A scroll over the footer area.
    pub(super) fn footer_wheel(&mut self, _event: &NSEvent, p: (f64, f64)) -> bool {
        let over = self.card.hit(p.0 - self.win.0, p.1 - self.win.1, self.ctrl.thread.menu.open);
        matches!(over, CardHit::Footer(_, _))
    }
}
