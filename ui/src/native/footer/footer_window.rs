//! The composer's glue on the app: keeps the always-on input aligned without stealing focus,
//! routes chip clicks, mic dictation toggles, and circular send actions to `leko-voice`.

use super::*;
use crate::native::{emit, emit_line};
use crate::native::footer::app_discovery;
use crate::native::footer::layout::{composer_layout_top, needs_scroll, text_grow, wants_hand, ComposerHit, ComposerLayout, BODY_FONT_PT};
use crate::native::footer::mode::{box_key, fill_text, Action, BoxKey};
use crate::native::footer::upload_panel;
use crate::native::thread::reply_thumbs::{reply_notes, reply_ratings};
use objc2_app_kit::NSEventModifierFlags;

#[path = "../settings_pages/browse_models/browse_app.rs"] mod browse_app;
#[path = "../settings_pages/add_model/form/typing_fields/form_app.rs"] pub(super) mod form_app;

/// Draws again once AppKit has handled the current event, so a typed line is measured.
fn refresh_soon() { DispatchQueue::main().exec_async(|| with_app(|app| app.refresh())); }

/// The user's typing changed the box: draw now, inside the edit, so a removed or added line
/// and the box's new height show in the same frame and the caret never hops.
fn text_edited() { with_app(|app| app.refresh()); }

impl App {
    /// The composer's layout for the current options and box height.
    fn composer(&self) -> ComposerLayout {
        let labels: Vec<&str> = self.ctrl.footer.options().iter().map(|o| o.label.as_str()).collect();
        composer_layout_top(crate::corner_column::COLUMN_W, &labels, self.ctrl.footer.grow, self.ctrl.footer.index, self.ctrl.footer.top)
    }

    /// Grows or shrinks the box to its typed lines and lays the card out again right away when
    /// that changes (the second pass finds the same height and stops). The scroll bar exists
    /// only past the last line.
    fn fit_box(&mut self) {
        let lines = self.typer.line_count();
        self.typer.set_overflow(needs_scroll(lines));
        let grow = text_grow(lines, self.typer.line_h());
        if grow == self.ctrl.footer.grow { return; }
        self.ctrl.footer.grow = grow;
        self.refresh();
    }

    /// Draws the composer and keeps the passive input aligned with it.
    pub(super) fn sync_footer(&mut self, visible: bool, entering: bool, now: f64) {
        self.browse_sync(visible);
        self.form_sync(visible);
        if reply_notes::stale(&self.ctrl.thread, visible) { self.end_note(true); }
        self.ctrl.thread.rules.trim_footer(&mut self.ctrl.footer);
        if visible {
            let has_text = !self.typer.text().trim().is_empty() || !self.ctrl.footer.pending_text.is_empty();
            self.card.render_footer(&self.ctrl.footer, &self.ctrl.thread.menu, self.palette, has_text, now);
            if let Some(cell) = self.card.footer.input {
                let at = (self.card.card_x + cell.0, self.card.card_y + cell.1, cell.2, cell.3);
                if !self.typer.is_open() {
                    let rise = entering.then_some(0.0);
                    self.typer.on_edit = Some(text_edited);
                    // A click on the pill asked for the caret (typing and Esc work at once); a spoken message did not.
                    let caret = std::mem::take(&mut self.ctrl.caret_asked);
                    if caret { panel::allow_key_focus(true); }
                    self.typer.open(&self.panel.window, self.win.3, at, self.palette, BODY_FONT_PT + 2.5, caret, rise);
                } else {
                    self.typer.set_frame(self.win.3, at);
                    // Back from the settings look: the keys go back to where they were before it.
                    if self.typer.bring_back(&self.panel.window) == Some(false) { panel::allow_key_focus(false); self.panel.resign(); }
                }
                self.typer.set_theme(self.palette);
                self.search_sync();
                let hint = if self.ctrl.thread.rules.searching { "" } else { reply_notes::hint(self.ctrl.thread.note.as_ref(), self.ctrl.footer.dictating) };
                self.typer.set_placeholder(hint);
                self.take_dictation();
                self.fit_box();
            } else if self.typer.put_away(&self.panel.window) {
                // The settings look has no box: the window takes the keys, so Esc shuts it.
                panel::allow_key_focus(true);
                self.panel.window.makeKeyWindow();
            }
        } else if self.typer.is_open() {
            self.typer.close(&self.panel.window);
            self.ctrl.footer.dictating = false;
            self.ctrl.footer.grow = 0.0;
            panel::allow_key_focus(false);
            self.panel.resign();
        }
    }

    /// Dictated words waiting in the footer go into the open box (space-joined, one space after),
    /// and the box takes focus with the caret at the end.
    fn take_dictation(&mut self) {
        let Some(words) = self.ctrl.footer.take_pending() else { return };
        if self.ctrl.thread.rules.searching { self.ctrl.footer.dictating = false; return; }
        self.typer.set_text(&fill_text(&self.typer.text(), &words));
        self.ctrl.footer.dictating = false;
        panel::allow_key_focus(true);
        self.typer.focus(&self.panel.window);
    }

    /// A press on the composer area at footer-local `(x, y)`. Returns false when the press goes
    /// on to the text field itself, so macOS places the caret, selects words and drags.
    pub(super) fn footer_click(&mut self, x: f64, y: f64, _now: f64) -> bool {
        let lay = self.composer();
        let hit = lay.hit(x, y);
        if hit != ComposerHit::Input { self.blur_box(); }
        match hit {
            ComposerHit::Chip(i) => self.footer_pick(i),
            ComposerHit::Prev | ComposerHit::Next => { app_discovery::chevron_row::on_hit(&mut self.ctrl.footer, &hit); refresh_soon(); }
            ComposerHit::Send => self.footer_submit(),
            ComposerHit::Mic => {
                self.ctrl.footer.dictating = !self.ctrl.footer.dictating;
                self.ctrl.footer.dictate_pending = self.ctrl.footer.dictating;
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

    /// A press on the bar's empty top row or its typing line starts the hold that opens the
    /// menu, or folds it when it is open. A press on a button, a chip or a row starts none.
    pub(super) fn bar_press(&mut self, hit: CardHit, lp: (f64, f64), p: (f64, f64), now: f64) {
        self.ctrl.press_elsewhere(if let CardHit::Row(i) = hit { Some(i) } else { None });
        let plain = match hit { CardHit::Bar => true, CardHit::Footer(x, y) => self.composer().hit(x, y) == ComposerHit::Input, _ => false };
        if plain && self.card.on_bar(lp.0, lp.1) { self.ctrl.thread.menu.hold.press(now, p); }
    }

    /// A press anywhere but the box: focus leaves the box (its text stays) and keys go back.
    pub(super) fn blur_box(&mut self) {
        if !self.typer.blur(&self.panel.window) { return; }
        panel::allow_key_focus(false);
        self.panel.resign();
    }

    /// Whether the pointer at footer-local `(x, y)` is over a button (chip, send, mic).
    pub(super) fn footer_hand(&self, x: f64, y: f64) -> bool {
        wants_hand(&self.composer().hit(x, y))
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

    /// A thumb click: an open note is saved first, then the rating. A set rating turns the box
    /// into a note box for that reply, with any typed text set aside.
    pub(super) fn thumb_click(&mut self, block: usize, up: bool) {
        self.end_note(true);
        let Some(line) = self.ctrl.rate(block, up) else { return };
        reply_ratings::save_logged(&support_dir(), &line);
        if !self.typer.is_open() || !reply_notes::ask(&mut self.ctrl.thread, &line, self.typer.text()) { return; }
        self.typer.set_text("");
        panel::allow_key_focus(true);
        self.typer.focus(&self.panel.window);
    }

    /// Ends note mode, saving a non-blank note when `keep`, and puts the set-aside draft back.
    /// False when no note was open.
    fn end_note(&mut self, keep: bool) -> bool {
        let typed = if self.typer.is_open() { self.typer.text() } else { String::new() };
        let Some(draft) = reply_notes::end(&mut self.ctrl.thread, &support_dir(), &typed, keep, reply_ratings::wall_ms()) else { return false };
        if self.typer.is_open() { self.typer.set_text(&draft); }
        true
    }

    /// Return or the send button: a note box saves its note; otherwise the box is sent.
    fn footer_submit(&mut self) {
        if self.ctrl.thread.rules.searching { return self.search_submit(); }
        if self.end_note(true) { return; }
        if self.ctrl.send_needs_models() { return; }
        let text = self.typer.text();
        if let Some(line) = self.ctrl.footer.submit_composer(&text) {
            self.typer.set_text("");
            emit_line(&line);
        }
    }

    /// A key press while the composer is open: `Some(swallow)` when the composer decides it,
    /// `None` when it is not open. Return sends; Shift or Option with Return adds a line.
    pub(super) fn footer_key(&mut self, event: &NSEvent) -> Option<bool> {
        let newline_mod = event.modifierFlags().intersects(NSEventModifierFlags::Shift | NSEventModifierFlags::Option);
        let plain = !event.modifierFlags().intersects(NSEventModifierFlags::Command | NSEventModifierFlags::Control);
        let letter = event.charactersIgnoringModifiers().and_then(|s| s.to_string().chars().next()).filter(|_| plain);
        // Cmd-V in an open add form pastes the clipboard into the lit row.
        const KEY_V: u16 = 9;
        if !plain && event.keyCode() == KEY_V && self.ctrl.footer.settings && event.modifierFlags().intersects(NSEventModifierFlags::Command) {
            let pasted = crate::native::settings_pages::add_model::form::form_send::clipboard();
            if self.ctrl.form_paste(&pasted) { refresh_soon(); return Some(true); }
        }
        self.footer_code(event.keyCode(), newline_mod, letter)
    }

    /// `footer_key` by key code and modifier, so the debug pill can post keys too.
    pub(super) fn footer_code(&mut self, code: u16, newline_mod: bool, letter: Option<char>) -> Option<bool> {
        if !self.ctrl.card.visible() || !self.typer.is_open() { return None; }
        // The Settings page takes the keys (arrows, Return, Space); Esc goes on to shut it.
        if self.ctrl.footer.settings { let taken = self.ctrl.page_key_text(code, letter, newline_mod, crate::native::now_ms()); refresh_soon(); return taken; }
        // A long list: a letter jumps, arrows step, while the box is empty and not in type mode.
        let searching = self.ctrl.thread.rules.searching;
        if searching && code == 53 { self.search_escape(); refresh_soon(); return Some(true); }
        if code == 53 && self.ctrl.thread.rules.names_escape() { refresh_soon(); return Some(true); }
        if code == 48 && self.typer.text().is_empty() && self.ctrl.thread.rules.names_key_open() { refresh_soon(); return Some(true); }
        // Right and left arrow work a rule card's chevron while the box is empty.
        if matches!(code, 123 | 124) && self.typer.text().is_empty() && self.ctrl.thread.rules.chevron_key(code == 124) { refresh_soon(); return Some(true); }
        if !searching && app_discovery::route_key(&mut self.ctrl.footer, code, letter, self.typer.text().is_empty()) { refresh_soon(); return Some(true); }
        let focused = self.typer.is_focused(&self.panel.window);
        match box_key(code, newline_mod) {
            BoxKey::Send => { self.footer_submit(); Some(true) }
            BoxKey::NewLine => { refresh_soon(); Some(!focused) }
            BoxKey::Leave => {
                // Esc ends an open note first; otherwise it shuts one thing: a list, else the bar.
                // The keys stay while the bar stays, so the next Esc shuts the next thing.
                let noted = self.end_note(false);
                if !noted { self.ctrl.key("cancel", crate::native::now_ms()); }
                if noted || !self.ctrl.card.visible() { panel::allow_key_focus(false); self.panel.resign(); }
                Some(true)
            }
            BoxKey::Pass => { refresh_soon(); Some(false) }
        }
    }

    /// A scroll on the card. Over the text box it goes to the box's own scroll bar; elsewhere
    /// on the footer it stops; above the footer it scrolls the thread.
    /// A turn of the wheel by `d` moves the rows of the page shown (the Models and Browse pages); false when none is.
    pub(crate) fn page_wheel(&mut self, d: f64) -> bool {
        let lists = &mut self.ctrl.thread.menu.lists;
        if !lists.wheel_page() { return false; }
        lists.scroll_by(-d);
        refresh_soon();
        true
    }

    pub(super) fn footer_wheel(&mut self, event: &NSEvent, p: (f64, f64), step: f64) -> bool {
        // The Models and Browse pages scroll their own rows; the title stays and the thread does not move.
        if self.page_wheel(event.scrollingDeltaY() * step) { return true; }
        match self.card.hit(p.0 - self.win.0, p.1 - self.win.1, &self.ctrl.thread.menu) {
            CardHit::Footer(x, y) => !(self.typer.is_open() && self.composer().on_field(x, y, self.typer.line_h(), self.ctrl.footer.dictating)),
            _ => {
                let dy = event.scrollingDeltaY() * step;
                let at = (p.0 - self.win.0, p.1 - self.win.1);
                // Over an inner list only the list moves; the offset is kept for the next draw.
                if let Some(offset) = self.card.list_wheel(at.0, at.1, dy) { self.ctrl.thread.rules.list_offset = offset; true } else { self.card.scroll_by(dy) }
            }
        }
    }
}
