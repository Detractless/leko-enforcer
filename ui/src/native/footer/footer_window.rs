//! The footer's glue on the app: it draws the footer, opens and closes the type input together
//! with the panel's key focus, and turns a click, key or wheel on the footer into one line for
//! leko-voice. This file is a child module of `native/app.rs`, so it reaches the app's own state.
//! The panel never activates the app: key focus is given only while the type input is open.

use super::*;
use crate::native::emit_line;
use crate::native::footer::layout::{select_layout, type_layout, Cell, BODY_FONT_PT};
use crate::native::footer::mode::Action;
use crate::native::footer::upload_panel;

impl App {
    /// Draws the footer and keeps the type input and the panel's key focus in step with it.
    pub(super) fn sync_footer(&mut self, visible: bool) {
        if visible { self.card.render_footer(&self.ctrl.footer, self.palette); }
        let typing = visible && self.ctrl.footer.is_typing();
        if typing && !self.typer.is_open() {
            if let Some(cell) = self.card.footer.input {
                panel::allow_key_focus(true);
                let at = (self.card.card_x + cell.0, self.card.card_y + cell.1, cell.2, cell.3);
                self.typer.open(&self.panel.window, self.win.3, at, self.palette, BODY_FONT_PT);
            }
        } else if !typing && self.typer.is_open() {
            self.typer.close(&self.panel.window);
        }
        let keys = self.keyboard_start.is_some() || self.typer.is_open();
        panel::allow_key_focus(keys);
        if !keys { self.panel.resign(); }
    }

    /// A click on the footer at card-local `x`.
    pub(super) fn footer_click(&mut self, x: f64) {
        let f = &self.ctrl.footer;
        let layout = if f.is_typing() { type_layout(CARD_W) } else { select_layout(f.count(), CARD_W) };
        match layout.cell_at(x) {
            Some(Cell::Prev) => { self.ctrl.footer.cycle(-1); }
            Some(Cell::Next) => { self.ctrl.footer.cycle(1); }
            Some(Cell::Option(i)) => self.footer_pick(i),
            Some(Cell::Label) => self.footer_pick(self.ctrl.footer.index),
            Some(Cell::Back) => { self.ctrl.footer.cancel(); }
            Some(Cell::Apply) => self.footer_submit(),
            Some(Cell::Input) | None => {}
        }
    }

    fn footer_pick(&mut self, i: usize) {
        match self.ctrl.footer.activate(i) {
            Action::Send(line) => emit_line(&line),
            Action::PickFile(i) => {
                let Some(path) = upload_panel::pick_file() else { return };
                if let Some(line) = self.ctrl.footer.file(i, &path.to_string_lossy()) { emit_line(&line); }
            }
            Action::EnterType | Action::Nothing => {}
        }
    }

    fn footer_submit(&mut self) {
        let text = self.typer.text();
        if let Some(line) = self.ctrl.footer.submit(&text) { emit_line(&line); }
    }

    /// A key press (key code). True when the footer used it, so the card does not also act on it.
    /// While typing only Enter and Escape are taken; every other key goes on to the input.
    pub(super) fn footer_key(&mut self, code: u16) -> bool {
        if !self.ctrl.card.visible() || self.keyboard_start.is_some() || self.ctrl.footer.count() == 0 { return false; }
        if self.ctrl.footer.is_typing() {
            match code {
                36 | 76 => self.footer_submit(),
                53 => { self.ctrl.footer.cancel(); }
                _ => return false,
            }
            return true;
        }
        match code {
            123 => self.ctrl.footer.cycle(-1),
            124 => self.ctrl.footer.cycle(1),
            36 | 76 => { self.footer_pick(self.ctrl.footer.index); true }
            _ => false,
        }
    }

    /// A scroll over the footer cycles the options instead of scrolling the thread.
    pub(super) fn footer_wheel(&mut self, event: &NSEvent, p: (f64, f64)) -> bool {
        let over = self.card.hit(p.0 - self.win.0, p.1 - self.win.1, self.ctrl.thread.menu.open);
        if !matches!(over, CardHit::Footer(_)) { return false; }
        self.ctrl.footer.wheel(event.scrollingDeltaY(), event.hasPreciseScrollingDeltas());
        true
    }
}
