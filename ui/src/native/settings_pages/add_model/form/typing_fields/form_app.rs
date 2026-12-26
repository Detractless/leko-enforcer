//! The app's side of the add form boxes. While an add form stands at its page, the lit text row has
//! a real one-line text box over it (a password box for the Key row); its words are mirrored into
//! the form on every edit. When the form is left by any way, or the row changes to one that takes no
//! text, the box is removed (the key box empties first) and the keys go back to the message bar.
//! This file is a child module of `native/footer/footer_window.rs`, so it reaches the app's own state.

use super::super::*;
use crate::native::model_strip::strip_lists::{Open, Page};
use crate::native::model_strip::strip_sizes::{BUTTON_PAD, NAME_PT};
use crate::native::settings_pages::add_model::form::form_fields::{wipe, Field};
use crate::native::settings_pages::add_model::form::form_lines::words_x;
use crate::native::settings_pages::add_model::form::key_box::KeyBox;
use crate::native::settings_pages::page_sizes::row_rect_of;

use crate::native::settings_pages::add_model::form::folder_mark::MARK_ROOM;

/// The two boxes an add form may have, at most one open: the row it sits in and the words' owner.
#[derive(Default)]
pub struct FormBoxes {
    pub text: crate::native::footer::type_field::TypeField,
    pub key: KeyBox,
    /// The row's field that the open box belongs to.
    pub field: Option<Field>,
}

/// A box heard an edit: its words go to the form, inside the edit, and the page draws again.
fn box_edited() { with_app(|app| { app.form_mirror(); app.refresh(); }); }

impl FormBoxes {
    pub fn is_open(&self) -> bool { self.field.is_some() }
}

impl App {
    /// Keeps the box in step with the form. Called at the start of every footer sync.
    pub(super) fn form_sync(&mut self, visible: bool) {
        let lists = &self.ctrl.thread.menu.lists;
        let on = visible && self.ctrl.footer.settings && lists.page == Page::Form && lists.open == Open::Menu && !self.ctrl.thread.menu.moving();
        let want = if on { lists.form.as_ref().and_then(|f| f.box_field().map(|field| (field, f.focus, field.title()))) } else { None };
        let Some((field, at, title)) = want else { return self.form_close() };
        if self.form_boxes.field.is_some() && self.form_boxes.field != Some(field) { self.form_close(); }
        let Some(row) = row_rect_of(&self.ctrl.thread.menu.lists.page_rows(), at) else { return self.form_close() };
        let x = row.0 + words_x(title);
        let (bar_x, bar_y) = self.card.bar_origin();
        let end = row.0 + row.2 - BUTTON_PAD - if field == Field::File { MARK_ROOM } else { 0.0 };
        let cell = (x + bar_x, row.1 + bar_y, (end - x).max(1.0), row.3);
        if self.form_boxes.is_open() {
            let refill = self.ctrl.thread.menu.lists.form.as_mut().is_some_and(|f| f.take_refill());
            if refill {
                let words = self.ctrl.thread.menu.lists.form.as_ref().map(|f| f.box_words(field)).unwrap_or_default();
                if field != Field::Key { self.form_boxes.text.set_text(&words); }
            }
            if field == Field::Key { self.form_boxes.key.set_frame(self.win.3, cell); self.form_boxes.key.set_theme(self.palette); }
            else { self.form_boxes.text.set_frame(self.win.3, cell); self.form_boxes.text.set_theme(self.palette); }
            self.form_mirror();
        } else {
            let mut words = self.ctrl.thread.menu.lists.form.as_ref().map(|f| f.box_words(field)).unwrap_or_default();
            panel::allow_key_focus(true);
            if field == Field::Key {
                self.form_boxes.key.on_edit = Some(box_edited);
                self.form_boxes.key.open(&self.panel.window, self.win.3, cell, self.palette, NAME_PT);
                self.form_boxes.key.set_placeholder(field.hint());
                self.form_boxes.key.set_text(&words);
                wipe(&mut words);
            } else {
                self.form_boxes.text.one_line = true;
                self.form_boxes.text.on_edit = Some(box_edited);
                self.form_boxes.text.open(&self.panel.window, self.win.3, cell, self.palette, NAME_PT, true, None);
                self.form_boxes.text.set_placeholder(field.hint());
                self.form_boxes.text.set_text(&words);
                self.form_boxes.text.focus(&self.panel.window);
            }
            self.form_boxes.field = Some(field);
        }
        if let Some(f) = self.ctrl.thread.menu.lists.form.as_mut() { f.boxed = true; }
    }

    /// The box's words go to the form, which keeps what its limit allows; the box is set to that.
    pub(in crate::native) fn form_mirror(&mut self) {
        let Some(field) = self.form_boxes.field else { return };
        let key = field == Field::Key;
        let mut typed = if key { self.form_boxes.key.text() } else { self.form_boxes.text.text() };
        let mut kept = self.ctrl.thread.menu.lists.form.as_mut().map(|form| form.from_box(field, &typed)).unwrap_or_else(|| typed.clone());
        if kept != typed {
            if key { self.form_boxes.key.set_text(&kept) } else { self.form_boxes.text.set_text(&kept) }
        }
        // The key's two passing copies are wiped: only the form and the box keep it.
        if key { wipe(&mut typed); wipe(&mut kept); }
    }

    /// Takes the boxes away, if there are any: the key box empties itself, and the message bar's box
    /// gets the keys back with the card.
    pub(in crate::native) fn form_close(&mut self) {
        if let Some(f) = self.ctrl.thread.menu.lists.form.as_mut() { f.boxed = false; }
        if self.form_boxes.field.take().is_none() { return; }
        if self.form_boxes.key.is_open() { self.form_boxes.key.close(&self.panel.window); }
        if self.form_boxes.text.is_open() { self.form_boxes.text.close(&self.panel.window); }
    }

    /// A press on the lit text row with a box open goes on to the box: false then.
    pub(in crate::native) fn form_row_click(&mut self, i: usize) -> bool {
        let lists = &self.ctrl.thread.menu.lists;
        let lit = lists.form.as_ref().is_some_and(|f| f.focus == i);
        if lit && self.form_boxes.is_open() && lists.page == Page::Form && lists.open == Open::Menu {
            panel::allow_key_focus(true);
            self.panel.window.makeKeyWindow();
            return true;
        }
        false
    }
}
