//! The composer's glue on the app: keeps the always-on input aligned without stealing focus,
//! routes chip clicks, mic dictation toggles, and circular send actions to `leko-voice`.

use super::*;
use crate::native::{emit, emit_line};
use crate::native::footer::layout::{composer_layout, ComposerHit, BODY_FONT_PT};
use crate::native::footer::mode::Action;
use crate::native::footer::upload_panel;

impl App {
    /// Draws the composer and keeps the passive input aligned with it.
    pub(super) fn sync_footer(&mut self, visible: bool, now: f64) {
        if visible {
            let has_text = !self.typer.text().trim().is_empty();
            self.card.render_footer(&self.ctrl.footer, self.palette, has_text, now);
            if let Some(cell) = self.card.footer.input {
                let at = (self.card.card_x + cell.0, self.card.card_y + cell.1, cell.2, cell.3);
                if !self.typer.is_open() {
                    self.typer.open(&self.panel.window, self.win.3, at, self.palette, BODY_FONT_PT + 1.5, false);
                } else {
                    self.typer.set_frame(self.win.3, at);
                }
                self.typer.set_placeholder(if self.ctrl.footer.dictating { "Listening\u{2026}" } else { "Type a message..." });
            }
        } else if self.typer.is_open() {
            self.typer.close(&self.panel.window);
            self.ctrl.footer.dictating = false;
            let keys = self.keyboard_start.is_some();
            panel::allow_key_focus(keys);
            if !keys { self.panel.resign(); }
        }
    }

    /// A click on the composer area at footer-local `(x, y)`.
    pub(super) fn footer_click(&mut self, x: f64, y: f64, _now: f64) {
        let labels: Vec<&str> = self.ctrl.footer.options().iter().map(|o| o.label.as_str()).collect();
        match composer_layout(CARD_W, &labels).hit(x, y) {
            ComposerHit::Chip(i) => self.footer_pick(i),
            ComposerHit::Send => self.footer_submit(),
            ComposerHit::Mic => {
                self.ctrl.footer.dictating = !self.ctrl.footer.dictating;
                emit(if self.ctrl.footer.dictating { "ptt_start" } else { "ptt_end" });
            }
            ComposerHit::Input => {
                panel::allow_key_focus(true);
                self.typer.focus(&self.panel.window);
            }
            ComposerHit::None => {}
        }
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
        if !self.ctrl.card.visible() || self.keyboard_start.is_some() || !self.typer.is_open() { return false; }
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
