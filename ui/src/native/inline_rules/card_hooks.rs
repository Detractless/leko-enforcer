//! The card's methods for the rule cards: the wheel over an inner list and the probe report. This
//! file is a child module of `native/card_layers.rs`, so it reaches the card's own layers and
//! scroll.

use super::*;
use crate::native::inline_rules::RuleViews;
use serde_json::{json, Value};

impl CardLayers {
    /// A wheel of `dy` (natural scrolling) at a window point. When it is over the card's inner
    /// list, only that list moves and its new offset comes back; otherwise None and the thread
    /// scrolls as before.
    pub fn list_wheel(&mut self, x: f64, y: f64, dy: f64) -> Option<f64> {
        let (cx, cy) = (x - self.card_x, y - self.card_y);
        if cx < 0.0 || cx >= CARD_W || cy < TOP_MARGIN || cy >= TOP_MARGIN + self.view_h() { return None; }
        self.bubbles.inline.wheel(cx, cy - TOP_MARGIN + self.scroll, -dy)
    }

    /// Everything a probe checks, with rects in global points: each drawn piece, the view state
    /// and the list.
    pub fn inline_report(&self, win: (f64, f64), views: &RuleViews) -> Value {
        let g = self.to_global(win);
        let pieces: Vec<Value> = self.bubbles.inline.facts.iter().map(|(r, fact)| {
            let mut piece = fact.clone();
            piece["rect"] = json!([r.0 + g.0, r.1 + g.1, r.2, r.3]);
            piece
        }).collect();
        let hits: Vec<Value> = self.bubbles.inline.hits.iter().map(|(r, h)| json!({ "hit": format!("{h:?}"), "rect": [r.0 + g.0, r.1 + g.1, r.2, r.3] })).collect();
        let list = self.bubbles.inline.list.as_ref().map(|(view, spec)| {
            let rows: Vec<Value> = spec.hits.iter().map(|(r, h)| json!({ "hit": format!("{h:?}"), "rect": [view.0 + r.0 + g.0, view.1 + r.1 - self.bubbles.inline.offset + g.1, r.2, r.3] })).collect();
            json!({ "view": [view.0 + g.0, view.1 + g.1, view.2, view.3], "content_h": spec.content_h, "offset": self.bubbles.inline.offset, "rows": rows })
        });
        json!({ "view": views.report(), "pieces": pieces, "hits": hits, "list": list, "bottom": self.bubbles.inline.bottom + g.1,
            "scroll": self.scroll, "viewport": [win.0 + self.card_x, win.1 + self.card_y + TOP_MARGIN, CARD_W, self.view_h()] })
    }
}
