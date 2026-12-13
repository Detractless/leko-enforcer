//! Term hints in Maeve's finished reply bubbles: a dotted underline under each Leko term and
//! a tooltip with its definition while the pointer rests on one. The finder is pure logic and
//! builds on every platform; the layers and the tooltip panel are macOS only. Nothing here
//! runs on a timer: work happens only when the thread is rebuilt or the pointer moves over
//! the open card.

pub mod term_spans;
#[cfg(target_os = "macos")]
pub mod tooltip;
#[cfg(target_os = "macos")]
pub mod underlines;

#[cfg(target_os = "macos")]
pub use hints::TermHints;

#[cfg(target_os = "macos")]
mod hints {
    use super::term_spans::{find, terms};
    use super::tooltip::Tooltip;
    use super::underlines::{layer, pieces, Piece};
    use crate::native::palette::{Gray, Palette};
    use crate::native::Rect;
    use objc2::rc::Retained;
    use objc2_app_kit::NSFont;
    use objc2_quartz_core::{CALayer, CAShapeLayer};
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// The underline is the reply's text colour at this share of its opacity.
    const UNDER_ALPHA: f64 = 0.55;
    /// The hover area reaches this far under a line, so the dotted line itself counts.
    const UNDER_REACH: f64 = 3.0;

    /// How many term lookups the pointer has run. Moves with no card open run none.
    static LOOKUPS: AtomicUsize = AtomicUsize::new(0);

    pub struct TermHints {
        marks: Vec<Piece>,
        layers: Vec<Retained<CAShapeLayer>>,
        tooltip: Option<Tooltip>,
        shown: Option<usize>,
        /// The inline Rule Form or Rules Table piece whose detail the one tooltip shows.
        note: Option<usize>,
        /// Debug pill only: off draws no underline, so a test can compare pixels.
        pub enabled: bool,
    }

    impl Default for TermHints {
        fn default() -> TermHints { TermHints { marks: Vec::new(), layers: Vec::new(), tooltip: None, shown: None, note: None, enabled: true } }
    }

    impl TermHints {
        /// Drops every underline, for a rebuild of the thread. The tooltip hides.
        pub fn clear_marks(&mut self) {
            for l in self.layers.drain(..) { l.removeFromSuperlayer(); }
            self.marks.clear();
            self.hide();
        }

        /// The thread closed: underlines and the tooltip panel are freed.
        pub fn free(&mut self) {
            self.clear_marks();
            if let Some(t) = self.tooltip.take() { t.close(); }
        }

        /// Underlines every term of one finished reply bubble whose text layer has `frame`
        /// (content coordinates). A reply with no term adds nothing at all.
        pub fn underline(&mut self, parent: &CALayer, text: &str, font: &NSFont, frame: Rect, ink: Gray, scale: f64) {
            if !self.enabled { return; }
            let spans = find(text);
            if spans.is_empty() { return; }
            let found = pieces(text, &spans, font, frame);
            if let Some(l) = layer(parent, &found, Gray { level: ink.level, alpha: ink.alpha * UNDER_ALPHA }, scale) {
                self.layers.push(l);
                self.marks.extend(found);
            }
        }

        fn mark_at(&self, (x, y): (f64, f64)) -> Option<usize> {
            LOOKUPS.fetch_add(1, Ordering::Relaxed);
            self.marks.iter().position(|m| {
                let (mx, my, mw, mh) = m.area;
                x >= mx && x < mx + mw && y >= my && y < (my + mh).max(m.line_y) + UNDER_REACH
            })
        }

        /// The pointer moved. `at` is its content point when it is over the card's thread,
        /// and `to_global` turns content points into global ones. Shows, moves or hides the
        /// one tooltip.
        pub fn hover(&mut self, at: Option<(f64, f64)>, to_global: (f64, f64), p: &Palette, screen: Rect, primary_h: f64, scale: f64) {
            let hit = match at { Some(at) if !self.marks.is_empty() => self.mark_at(at), _ => None };
            let Some(i) = hit else { return self.hide() };
            if self.shown == Some(i) { return; }
            let mark = self.marks[i];
            let Some(said) = terms().get(mark.term).map(|t| t.tooltip.as_str()) else { return self.hide() };
            let near = (mark.area.0 + to_global.0, mark.area.1 + to_global.1, mark.area.2, mark.area.3);
            self.tooltip.get_or_insert_with(|| Tooltip::new(scale)).show(said, near, screen, p, primary_h);
            self.shown = Some(i);
        }

        pub fn hide(&mut self) {
            if let Some(t) = self.tooltip.as_mut() { t.hide(); }
            (self.shown, self.note) = (None, None);
        }

        /// Shows `said` in the same tooltip for an inline Rule Form or Rules Table piece `key`
        /// whose rect is `near` (global points). The same piece again changes nothing.
        pub fn show_note(&mut self, key: usize, said: &str, near: Rect, screen: Rect, p: &Palette, primary_h: f64, scale: f64) {
            if self.note == Some(key) { return; }
            self.tooltip.get_or_insert_with(|| Tooltip::new(scale)).show(said, near, screen, p, primary_h);
            (self.shown, self.note) = (None, Some(key));
        }

        /// The tooltip's layer tree and size while it shows, for the debug pixel check.
        pub fn tooltip_root(&self) -> Option<(&CALayer, f64, f64)> {
            self.tooltip.as_ref().filter(|t| t.shown).map(Tooltip::root)
        }

        /// Marks in global coordinates, layer count, tooltip facts and the lookup count.
        pub fn report(&self, to_global: (f64, f64)) -> serde_json::Value {
            let marks: Vec<serde_json::Value> = self.marks.iter().map(|m| serde_json::json!({
                "term": terms().get(m.term).map(|t| t.id.as_str()), "span": m.span,
                "rect": [m.area.0 + to_global.0, m.area.1 + to_global.1, m.area.2, m.area.3],
                "line_y": m.line_y + to_global.1, "baseline": m.baseline + to_global.1, "ink": [m.ink.0 + to_global.0, m.ink.1 + to_global.0],
            })).collect();
            serde_json::json!({ "enabled": self.enabled, "marks": marks, "layers": self.layers.len(),
                "tooltip_made": self.tooltip.is_some(), "tooltip": self.tooltip.as_ref().map(Tooltip::report),
                "shown": self.shown, "note": self.note, "lookups": LOOKUPS.load(Ordering::Relaxed) })
        }
    }
}
