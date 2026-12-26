//! The app's side of the Browse search box. While the Browse page stands still at its full width, a
//! real one-line text box (the message bar's own text box code) sits in the field and has the
//! cursor; its words are mirrored into the page on every edit, and the field's border is lit while
//! the box has the cursor. When Browse is left by any way, the box is removed and the keys go back
//! to the message bar's box. This file is a child module of `native/footer/footer_window.rs`, so
//! it reaches the app's own state, like the debug hooks.

use super::super::*;
use crate::corner_column::page_width::WIDE_W;
use crate::native::model_strip::strip_lists::{Open, Page};
use crate::native::model_strip::strip_sizes::NAME_PT;
use crate::native::settings_pages::browse_models::browse_rows::PLACEHOLDER;
use crate::native::settings_pages::browse_models::search_box::{box_room, in_window};
use crate::native::settings_pages::page_sizes::row_rect_of;

/// The box heard an edit: its words go to the page, inside the edit, and the page draws again.
fn box_edited() { with_app(|app| { app.browse_mirror(); app.refresh(); }); }

impl App {
    /// Keeps the box in step with the page. Called at the start of every footer sync: it opens the
    /// box over the field once the Browse page stands still, moves it with the page, and takes it
    /// away on any other page, with the card hidden or with the settings look gone.
    pub(super) fn browse_sync(&mut self, visible: bool) {
        let menu = &self.ctrl.thread.menu;
        let lists = &menu.lists;
        let on = visible && self.ctrl.footer.settings && lists.page == Page::Browse && lists.open == Open::Menu;
        let field = if on { row_rect_of(&lists.page_rows(), 0) } else { None };
        let Some(field) = field else { return self.browse_close() };
        let open = self.browse_box.is_open();
        // While the page glides it has no box: the field paints its own hint and words.
        if !open && (menu.moving() || menu.drawn_w() < WIDE_W - 0.5) { return; }
        let cell = in_window(box_room(field), self.card.bar_origin());
        if open {
            self.browse_box.set_frame(self.win.3, cell);
            self.browse_box.set_theme(self.palette);
            self.browse_mirror();
        } else {
            self.browse_box.one_line = true;
            self.browse_box.on_edit = Some(box_edited);
            panel::allow_key_focus(true);
            self.browse_box.open(&self.panel.window, self.win.3, cell, self.palette, NAME_PT, true, None);
            self.browse_box.set_placeholder(PLACEHOLDER);
            let b = &mut self.ctrl.thread.menu.lists.browse;
            b.shown = b.text.clone();
            self.browse_box.set_text(&b.text);
            self.browse_box.focus(&self.panel.window);
        }
        let lit = self.browse_box.is_focused(&self.panel.window) && self.panel.window.isKeyWindow();
        let b = &mut self.ctrl.thread.menu.lists.browse;
        (b.boxed, b.lit) = (true, lit);
    }

    /// The box's words go to the page, or the page's words to the box, whichever changed.
    pub(in crate::native) fn browse_mirror(&mut self) {
        if !self.browse_box.is_open() { return; }
        let typed = self.browse_box.text();
        if let Some(words) = self.ctrl.browse_words(&typed, now_ms()) { self.browse_box.set_text(&words); }
    }

    /// Takes the box away, if there is one: it frees its keys, so the message bar's box (put away for the
    /// settings look) gets them back with the card, and no cursor stays over another page.
    fn browse_close(&mut self) {
        let b = &mut self.ctrl.thread.menu.lists.browse;
        (b.boxed, b.lit) = (false, false);
        if self.browse_box.is_open() { self.browse_box.close(&self.panel.window); }
    }

    /// A press on row `i` of the open list or page. On the Browse field with the box open the press goes
    /// on to the box itself (the cursor lands where it was pressed); false then. Else the row acts.
    pub(in crate::native) fn row_click(&mut self, i: usize, x: f64, now: f64) -> bool {
        if self.ctrl.form_mark_click(i, x) { return true; }
        let lists = &self.ctrl.thread.menu.lists;
        if i == 0 && self.browse_box.is_open() && lists.page == Page::Browse && lists.open == Open::Menu {
            panel::allow_key_focus(true);
            self.panel.window.makeKeyWindow();
            return false;
        }
        if self.form_row_click(i) { return false; }
        self.ctrl.menu_row(i, now);
        true
    }
}
