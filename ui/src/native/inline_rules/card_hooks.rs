//! The card's methods for the inline Rule Form and Rules Table: the lit box under the
//! pointer, the detail tooltip and the probe report. This file is a child module of
//! `native/card_layers.rs`, so it reaches the card's own layers and scroll. The tooltip is the
//! one panel `term_hints/tooltip.rs` owns; no second panel is made.

use super::*;
use crate::native::inline_rules::RuleViews;
use serde_json::{json, Value};

/// A key per piece, so the same piece again does not redraw the tooltip.
fn note_key(hit: Hit) -> usize { match hit { Hit::Field(slot) => slot, Hit::Row(i) => 100 + i } }

impl CardLayers {
    /// Lights the box under the pointer, or none.
    pub fn hot_inline(&mut self, over: CardHit, p: &Palette) {
        self.bubbles.inline.set_hot(match over { CardHit::Inline(h) => Some(h), _ => None }, p);
    }

    /// The pointer rests on an inline field or row: its detail shows in the one tooltip.
    pub fn hover_inline(&mut self, hit: Hit, views: &RuleViews, win: (f64, f64), p: &Palette, screen: Rect, primary_h: f64) {
        let (Some(said), Some(r)) = (views.detail(hit), self.bubbles.inline.rect_of(hit)) else { return };
        let g = self.to_global(win);
        self.bubbles.hints.show_note(note_key(hit), &said, (r.0 + g.0, r.1 + g.1, r.2, r.3), screen, p, primary_h, self.scale);
    }

    /// Everything a probe checks, with rects in global points: each drawn piece, the lit box,
    /// the view state and the tooltip.
    pub fn inline_report(&self, win: (f64, f64), views: &RuleViews) -> Value {
        let g = self.to_global(win);
        let pieces: Vec<Value> = self.bubbles.inline.facts.iter().map(|(r, fact)| {
            let mut piece = fact.clone();
            piece["rect"] = json!([r.0 + g.0, r.1 + g.1, r.2, r.3]);
            piece
        }).collect();
        let hints = self.bubbles.hints.report(g);
        json!({ "view": views.report(), "pieces": pieces, "hot": self.bubbles.inline.hot.map(|h| format!("{h:?}")),
            "bottom": self.bubbles.inline.bottom + g.1, "note": hints["note"], "tooltip": hints["tooltip"],
            "viewport": [win.0 + self.card_x, win.1 + self.card_y + STRIP_H, CARD_W, self.view_h()] })
    }
}
