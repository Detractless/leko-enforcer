//! A term under the pointer: the hover tint with a brighter underline, and the click that asks
//! Maeve "What is TERM?" as one typed turn. No popup and no timer; the hot state is recomputed
//! from the pointer on each refresh.

use super::term_spans::terms;
use super::underlines::layer;
use super::TermHints;
use crate::native::palette::{Gray, Palette};
use crate::native::pill_layers::{as_path, cg, named, rounded_path, shape};

/// The tint behind a hovered term, in a dark and a light bubble.
const TINT_DARK: Gray = Gray { level: 1.0, alpha: 0.10 };
const TINT_LIGHT: Gray = Gray { level: 0.0, alpha: 0.08 };
const TINT_RADIUS: f64 = 4.0;
/// The hovered underline is the ink at this opacity.
const BRIGHT_ALPHA: f64 = 0.9;
/// A second click this soon after the first asks nothing more.
const DEBOUNCE_MS: f64 = 450.0;

/// The typed line for a term id: the same wire line a composer submit sends.
pub fn question_line(term: &str) -> String {
    let word = term_word(term);
    serde_json::json!({ "action": "footer_text", "node": "_composer", "id": "_composer", "text": format!("What is {word}?") }).to_string()
}

fn term_word(id: &str) -> String {
    terms().iter().find(|t| t.id == id).and_then(|t| t.forms.first().cloned()).unwrap_or_else(|| id.to_string())
}

/// Whether a click at `now` (ms) is too close to the last one that asked.
pub fn debounced(last: Option<f64>, now: f64) -> bool { last.is_some_and(|l| now - l < DEBOUNCE_MS) }

impl TermHints {
    /// The mark under a content point, for the card's hit test.
    pub fn term_at(&self, at: (f64, f64)) -> Option<usize> {
        if self.marks.is_empty() { None } else { self.mark_at(at) }
    }

    pub(super) fn drop_hot(&mut self) {
        for l in self.tint.drain(..) { l.removeFromSuperlayer(); }
        if let Some(b) = self.bright.take() { b.removeFromSuperlayer(); }
        self.hot = None;
    }

    /// Tints the term `hot` (every wrapped piece of it) with a brighter underline, or clears the
    /// tint. The same term again changes nothing.
    pub fn set_hot(&mut self, hot: Option<usize>, p: &Palette, scale: f64) {
        if self.hot == hot { return; }
        self.drop_hot();
        let Some(i) = hot else { return };
        let (Some(mark), Some(parent)) = (self.marks.get(i).copied(), self.parent.clone()) else { return };
        let group: Vec<_> = self.marks.iter().copied().filter(|m| m.term == mark.term && m.span == mark.span).collect();
        let ink = if p.fill.level < 0.5 { TINT_DARK } else { TINT_LIGHT };
        let tint = shape(&parent);
        let path = rounded_path_group(&group);
        tint.setPath(Some(as_path(&path)));
        tint.setFillColor(Some(&cg(ink)));
        tint.setStrokeColor(None);
        tint.setContentsScale(scale);
        named(&tint, "term-hot");
        self.tint.push(tint);
        self.bright = layer(&parent, &group, Gray { level: self.ink.level, alpha: self.ink.alpha * BRIGHT_ALPHA }, scale);
        self.hot = Some(i);
    }

    /// The line a click on mark `i` sends, or None when it is a repeat click.
    pub fn question(&mut self, i: usize, now_ms: f64) -> Option<String> {
        if debounced(self.clicked_at, now_ms) { return None; }
        let id = terms().get(self.marks.get(i)?.term)?.id.clone();
        self.clicked_at = Some(now_ms);
        Some(question_line(&id))
    }
}

fn rounded_path_group(group: &[super::underlines::Piece]) -> objc2_core_foundation::CFRetained<objc2_core_graphics::CGMutablePath> {
    let path = rounded_path(0.0, 0.0, 0.0, 0.0, [0.0; 4]);
    for m in group {
        let (x, y, w, h) = m.area;
        let one = rounded_path(x, y, w, h, [TINT_RADIUS; 4]);
        unsafe { objc2_core_graphics::CGMutablePath::add_path(Some(&path), std::ptr::null(), Some(&one)) };
    }
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_is_one_composer_turn() {
        let v: serde_json::Value = serde_json::from_str(&question_line("target")).unwrap();
        assert_eq!(v["action"], "footer_text");
        assert_eq!(v["node"], "_composer");
        assert!(v["text"].as_str().unwrap().starts_with("What is "));
    }

    #[test]
    fn a_quick_second_click_is_ignored() {
        assert!(!debounced(None, 1000.0));
        assert!(debounced(Some(1000.0), 1200.0));
        assert!(!debounced(Some(1000.0), 1600.0));
    }
}
