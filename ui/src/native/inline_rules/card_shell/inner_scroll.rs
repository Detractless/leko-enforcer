//! A list that scrolls inside its card: the viewer's rule list (up to about 176 px) and the
//! picker's checklist (at most 164 px). A wheel over it moves only the list, never the thread, and
//! row hit tests add the list offset. Pieces and hits are list-local: the origin is the viewport's
//! top-left corner with the list unscrolled.

use super::shell_layers::draw_piece;
use super::shell_layout::{Piece, R};
use crate::native::inline_rules::Hit;
use crate::native::palette::Palette;
use crate::native::pill_layers::{named, rect};
use crate::native::Rect;
use objc2::rc::Retained;
use objc2::Message;
use objc2_core_foundation::{CGPoint, CGRect};
use objc2_quartz_core::{CALayer, CATransaction};
use serde_json::Value;

#[derive(Clone, Debug, Default)]
pub struct ListSpec {
    /// The clipped viewport, in card coordinates.
    pub view: R,
    pub content_h: f64,
    pub pieces: Vec<Piece>,
    pub hits: Vec<(R, Hit)>,
}

fn inside(r: R, x: f64, y: f64) -> bool { x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3 }

/// Runs `f` with Core Animation's implicit actions off, so a layer moved inside it jumps instead
/// of gliding on by itself after the fingers stop.
pub fn with_actions_off<T>(f: impl FnOnce() -> T) -> T {
    CATransaction::begin();
    CATransaction::setDisableActions(true);
    let out = f();
    CATransaction::commit();
    out
}

/// Draws `spec` into `parent` inside a layer that clips at the viewport, moved by `(ox, oy)`, with
/// its content `offset` up. Returns the viewport and the content layer. One piece of the card
/// that scrolls and one that slides share this, so neither shows past its edge.
#[allow(clippy::too_many_arguments)]
pub fn clipped(parent: &CALayer, keep: &mut Vec<Retained<CALayer>>, spec: &ListSpec, (ox, oy): (f64, f64), offset: f64, p: &Palette, scale: f64, facts: &mut Vec<(Rect, Value)>) -> (Rect, Retained<CALayer>) {
    let view = (spec.view.0 + ox, spec.view.1 + oy, spec.view.2, spec.view.3);
    let clip = CALayer::new();
    clip.setMasksToBounds(true);
    clip.setFrame(rect(view.0, view.1, view.2, view.3));
    named(&clip, "list-clip");
    parent.addSublayer(&clip);
    keep.push(clip.retain());
    let inner = CALayer::new();
    inner.setFrame(rect(0.0, -offset, view.2, spec.content_h.max(view.3)));
    named(&inner, "list-inner");
    clip.addSublayer(&inner);
    let mut inner_facts = Vec::new();
    for piece in &spec.pieces { draw_piece(&inner, keep, piece, p, (0.0, 0.0), scale, &mut inner_facts); }
    facts.extend(inner_facts.into_iter().map(|(r, f)| ((r.0 + view.0, r.1 + view.1, r.2, r.3), f)));
    (view, inner)
}

/// Puts the list's layer at `-offset` with no glide.
pub fn slide(inner: &CALayer, offset: f64) {
    with_actions_off(|| {
        let f = inner.frame();
        inner.setFrame(CGRect::new(CGPoint::new(f.origin.x, -offset), f.size));
    });
}

impl ListSpec {
    /// The same list with its viewport moved.
    pub fn shifted(mut self, dx: f64, dy: f64) -> ListSpec {
        self.view = (self.view.0 + dx, self.view.1 + dy, self.view.2, self.view.3);
        self
    }

    /// The most the list can scroll: how far its content passes the viewport.
    pub fn max_offset(&self) -> f64 { (self.content_h - self.view.3).max(0.0) }

    /// `offset` kept inside the list.
    pub fn clamp(&self, offset: f64) -> f64 { offset.clamp(0.0, self.max_offset()) }

    /// A wheel of `dy` (positive moves the content up) at a card point. `Some(new offset)` when the
    /// list takes it, even at its ends; None when the point is outside or the list fits its
    /// viewport, so the thread scrolls as before.
    pub fn wheel(&self, offset: f64, x: f64, y: f64, dy: f64) -> Option<f64> {
        if !inside(self.view, x, y) || self.max_offset() <= 0.0 { return None; }
        Some(self.clamp(offset + dy))
    }

    /// The hit under a card point with the list scrolled by `offset`. A point outside the
    /// viewport hits nothing here, so a row scrolled out of sight can never be clicked.
    pub fn hit(&self, offset: f64, x: f64, y: f64) -> Option<Hit> {
        if !inside(self.view, x, y) { return None; }
        let (lx, ly) = (x - self.view.0, y - self.view.1 + self.clamp(offset));
        self.hits.iter().find(|(r, _)| inside(*r, lx, ly)).map(|(_, h)| *h)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list() -> ListSpec {
        let hits = (0..10).map(|i| ((0.0, i as f64 * 32.0, 196.0, 32.0), Hit::Row(i))).collect();
        ListSpec { view: (8.0, 8.0, 196.0, 176.0), content_h: 320.0, pieces: Vec::new(), hits }
    }

    /// AC-001: the list's layer moves with implicit actions off, and they come back after.
    #[test]
    fn the_list_moves_with_the_macs_own_glide_off() {
        assert!(!CATransaction::disableActions());
        let inside = with_actions_off(|| CATransaction::disableActions());
        assert!(inside, "actions are off inside the closure");
        assert!(!CATransaction::disableActions(), "and restored after it");
        let layer = CALayer::new();
        layer.setFrame(CGRect::new(CGPoint::new(0.0, 0.0), objc2_core_foundation::CGSize::new(100.0, 400.0)));
        slide(&layer, 40.0);
        assert_eq!(layer.frame().origin.y, -40.0);
        assert!(!CATransaction::disableActions());
    }

    /// AC-006: a wheel over a list moves only the list, and hit tests follow its offset.
    #[test]
    fn wheel_over_a_list_moves_only_the_list_and_hits_follow() {
        let l = list();
        assert_eq!(l.max_offset(), 144.0);
        assert_eq!(l.wheel(0.0, 50.0, 50.0, 40.0), Some(40.0), "over the list: the list takes it");
        assert_eq!(l.wheel(100.0, 50.0, 50.0, 400.0), Some(144.0), "clamped at the end, still swallowed");
        assert_eq!(l.wheel(0.0, 50.0, 50.0, -30.0), Some(0.0), "clamped at the top, still swallowed");
        assert_eq!(l.wheel(0.0, 300.0, 50.0, 40.0), None, "outside the list: the thread scrolls");
        let short = ListSpec { content_h: 100.0, ..l.clone() };
        assert_eq!(short.wheel(0.0, 50.0, 50.0, 40.0), None, "a list that fits leaves the wheel to the thread");
        assert_eq!(l.hit(0.0, 20.0, 8.0 + 10.0), Some(Hit::Row(0)));
        assert_eq!(l.hit(64.0, 20.0, 8.0 + 10.0), Some(Hit::Row(2)), "rows follow the offset");
        assert_eq!(l.hit(64.0, 20.0, 8.0 + 200.0), None, "below the viewport hits nothing");
    }
}
