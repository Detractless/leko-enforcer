//! Term hints in Maeve's finished reply bubbles and live cards: a dotted underline under each
//! Leko term. The pointer over one tints it and shows the hand; a click asks Maeve "What is
//! TERM?" like a typed question. There is no popup. The finder is pure logic and builds on every
//! platform; the layers are macOS only. Nothing here runs on a timer: work happens only when
//! the thread is rebuilt or the pointer moves or clicks.

pub mod term_spans;
#[cfg(target_os = "macos")]
pub mod term_click;
#[cfg(target_os = "macos")]
pub mod underlines;

#[cfg(target_os = "macos")]
pub use hints::TermHints;

#[cfg(target_os = "macos")]
mod hints {
    use super::term_spans::{find, terms};
    use super::underlines::{layer, pieces, Piece};
    use crate::native::palette::Gray;
    use crate::native::Rect;
    use objc2::rc::Retained;
    use objc2::Message;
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
        pub(super) marks: Vec<Piece>,
        pub(super) layers: Vec<Retained<CAShapeLayer>>,
        /// The layer the underlines live in, so the hot tint joins them.
        pub(super) parent: Option<Retained<CALayer>>,
        pub(super) ink: Gray,
        /// Found terms so far, so every piece of one wrapped term (and only it) shares a span.
        pub(super) spans: usize,
        /// The mark under the pointer, its tint rects and its brighter underline.
        pub(super) hot: Option<usize>,
        pub(super) tint: Vec<Retained<CAShapeLayer>>,
        pub(super) bright: Option<Retained<CAShapeLayer>>,
        pub(super) clicked_at: Option<f64>,
        /// Debug pill only: off draws no underline, so a test can compare pixels.
        pub enabled: bool,
    }

    impl Default for TermHints {
        fn default() -> TermHints {
            TermHints { marks: Vec::new(), layers: Vec::new(), parent: None, ink: Gray { level: 0.0, alpha: 1.0 }, spans: 0, hot: None, tint: Vec::new(), bright: None, clicked_at: None, enabled: true }
        }
    }

    impl TermHints {
        /// Drops every underline and the tint, for a rebuild of the thread.
        pub fn clear_marks(&mut self) {
            for l in self.layers.drain(..) { l.removeFromSuperlayer(); }
            self.marks.clear();
            self.spans = 0;
            self.drop_hot();
        }

        /// The thread closed: underlines are freed.
        pub fn free(&mut self) {
            self.clear_marks();
            self.parent = None;
        }

        /// Underlines every term of one finished reply bubble whose text layer has `frame`
        /// (content coordinates). A reply with no term adds nothing at all.
        /// `right` is true when the text layer is aligned right.
        pub fn underline(&mut self, parent: &CALayer, text: &str, font: &NSFont, frame: Rect, right: bool, ink: Gray, scale: f64) {
            if !self.enabled { return; }
            let spans = find(text);
            if spans.is_empty() { return; }
            let mut found = pieces(text, &spans, font, frame, right);
            if let Some(l) = layer(parent, &found, Gray { level: ink.level, alpha: ink.alpha * UNDER_ALPHA }, scale) {
                for m in &mut found { m.span += self.spans; }
                self.spans += spans.len();
                self.layers.push(l);
                self.marks.extend(found);
                (self.parent, self.ink) = (Some(parent.retain()), ink);
            }
        }

        /// The mark under a content point, if any.
        pub(crate) fn mark_at(&self, (x, y): (f64, f64)) -> Option<usize> {
            LOOKUPS.fetch_add(1, Ordering::Relaxed);
            self.marks.iter().position(|m| {
                let (mx, my, mw, mh) = m.area;
                x >= mx && x < mx + mw && y >= my && y < (my + mh).max(m.line_y) + UNDER_REACH
            })
        }

        /// Marks in global coordinates, layer count, the hot term and the lookup count.
        pub fn report(&self, to_global: (f64, f64)) -> serde_json::Value {
            let marks: Vec<serde_json::Value> = self.marks.iter().map(|m| serde_json::json!({
                "term": terms().get(m.term).map(|t| t.id.as_str()), "span": m.span,
                "rect": [m.area.0 + to_global.0, m.area.1 + to_global.1, m.area.2, m.area.3],
                "line_y": m.line_y + to_global.1, "baseline": m.baseline + to_global.1, "ink": [m.ink.0 + to_global.0, m.ink.1 + to_global.0],
            })).collect();
            serde_json::json!({ "enabled": self.enabled, "marks": marks, "layers": self.layers.len(),
                "hot": self.hot, "hot_layers": self.tint.len() + usize::from(self.bright.is_some()), "lookups": LOOKUPS.load(Ordering::Relaxed) })
        }
    }
}
