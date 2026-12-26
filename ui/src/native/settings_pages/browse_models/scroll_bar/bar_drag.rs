//! The list's state side of the Browse scroll bar: which pages the wheel scrolls, a press, a drag
//! and a release on the bar, and keeping the offset inside the list after an answer. Plain state with
//! no drawing, so every rule runs in a fast test.

use super::thumb_place::{bar_of, grab_zone, offset_at, Bar};
use crate::native::model_strip::strip_lists::{Open, Page, StripLists};

impl StripLists {
    /// True when a turn of the wheel moves the rows of the page (or list) now shown and not the thread:
    /// the model list, and the Models and Browse pages.
    pub fn wheel_page(&self) -> bool { self.open == Open::Models || (self.settings() && matches!(self.page, Page::Models | Page::Browse)) }

    /// The bar as it stands now; none off the Browse page and for a list that fits its room.
    pub fn bar_now(&self) -> Option<Bar> {
        if self.settings() && self.page == Page::Browse { bar_of(&self.page_rows(), self.scroll) } else { None }
    }

    /// True when bar point `(x, y)` is on the bar's grab strip: a press there never opens a model.
    pub fn bar_zone(&self, x: f64, y: f64) -> bool { self.settings() && self.page == Page::Browse && grab_zone(&self.page_rows(), x, y) }

    /// A press at bar point `(x, y)`. On the strip it takes hold of the bar (a press on the thumb keeps
    /// the list where it is, a press on the track centers the thumb there); false anywhere else.
    pub fn bar_grab(&mut self, x: f64, y: f64) -> bool {
        let Some(bar) = self.bar_now().filter(|_| self.bar_zone(x, y)) else { return false };
        let thumb = bar.thumb;
        let held = if y >= thumb.1 && y < thumb.1 + thumb.3 { y - thumb.1 } else { thumb.3 / 2.0 };
        self.grab = Some(held);
        self.scroll = offset_at(&bar, y, held);
        true
    }

    /// The pointer moved to bar height `y` while the bar is held: the list follows, and stops at both ends.
    pub fn bar_drag(&mut self, y: f64) -> bool {
        let (Some(held), Some(bar)) = (self.grab, self.bar_now()) else { return self.bar_release() };
        let to = offset_at(&bar, y, held);
        std::mem::replace(&mut self.scroll, to) != to
    }

    /// The button went up: the bar is let go. Always false, so a drag with no hold reads as nothing moved.
    pub fn bar_release(&mut self) -> bool { self.grab = None; false }

    /// After an answer or any change of the list: a list just shown starts at its top, and a list that
    /// got shorter is never left scrolled past its end.
    pub fn settle_browse(&mut self, just_shown: bool) {
        if self.page != Page::Browse { return; }
        if just_shown { self.scroll = 0.0; }
        self.scroll = self.scroll.clamp(0.0, self.max_scroll());
    }
}
