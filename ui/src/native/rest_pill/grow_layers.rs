//! The grow and the shrink on the screen's own animation engine. The bar's shape layer gets one
//! size, one place and one corner animation of 0.24 s from the pill's rect to the bar's (or back),
//! the contents get a late fade, and nothing is redrawn by timer: the engine draws every step.
//! The shape's own model is always hidden: only a running grow, or a shrink held at its end,
//! shows it. An open bar at rest has no box behind its parts, as before this piece.

use super::grow_steps::{grow_at, Event, Grow, Phase, BACK_CURVE, BAR_CORNER, CURVE, FADE_DELAY, FADE_SECS, SECS};
use super::pill_sizes::CORNER;
use crate::corner_column::placement::Rect;
use crate::native::inside;
use crate::native::palette::Palette;
use crate::native::pill_layers::{cg, named, rect};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_core_foundation::{CGPoint, CGSize};
use objc2_foundation::{NSNumber, NSString, NSValue};
use objc2_quartz_core::{kCAFillModeBackwards, kCAFillModeForwards, CABasicAnimation, CALayer, CAMediaTiming, CAMediaTimingFunction, CATransaction};

extern "C" {
    /// The screen's own clock, in seconds.
    fn CACurrentMediaTime() -> f64;
}

/// The keys of the animations this file adds.
pub const SIZE: &str = "grow-size";
pub const PLACE: &str = "grow-place";
pub const CORNER_KEY: &str = "grow-corner";
pub const SHOW: &str = "grow-show";
pub const CONTENTS: &str = "grow-contents";

fn run(layer: &CALayer, key: &str, path: &str, from: &AnyObject, to: &AnyObject, ease: &CAMediaTimingFunction, offset: f64, keep: bool) {
    let anim = CABasicAnimation::animationWithKeyPath(Some(&NSString::from_str(path)));
    unsafe {
        anim.setFromValue(Some(from));
        anim.setToValue(Some(to));
        // A move already `offset` seconds in began that long ago: it plays on to its end, once.
        anim.setBeginTime(layer.convertTime_fromLayer(CACurrentMediaTime(), None) - offset);
        // Only a shrink is held on screen at its end (until `clear`). A grow stays listed under
        // its key but shows nothing once it has ended: the layer's own hidden model is back.
        anim.setRemovedOnCompletion(false);
        if keep { anim.setFillMode(kCAFillModeForwards); }
    }
    anim.setTimingFunction(Some(ease));
    anim.setDuration(SECS);
    layer.addAnimation_forKey(&anim, Some(&NSString::from_str(key)));
}

fn size(r: Rect) -> Retained<NSValue> { unsafe { NSValue::valueWithSize(CGSize::new(r.2, r.3)) } }
fn middle(r: Rect) -> Retained<NSValue> { unsafe { NSValue::valueWithPoint(CGPoint::new(r.0 + r.2 / 2.0, r.1 + r.3 / 2.0)) } }
fn number(v: f64) -> Retained<NSNumber> { NSNumber::new_f64(v) }

/// One fade of `secs` that starts `wait` seconds from now (already running when `wait` is below
/// zero) and shows its first value until then. At its end the layer's own opacity is back.
fn fade(layer: &CALayer, key: &str, from: f64, to: f64, wait: f64, secs: f64) {
    let anim = CABasicAnimation::animationWithKeyPath(Some(&NSString::from_str("opacity")));
    unsafe {
        anim.setFromValue(Some(&number(from)));
        anim.setToValue(Some(&number(to)));
        anim.setBeginTime(layer.convertTime_fromLayer(CACurrentMediaTime(), None) + wait);
        anim.setFillMode(kCAFillModeBackwards);
        anim.setRemovedOnCompletion(false);
    }
    anim.setDuration(secs);
    layer.addAnimation_forKey(&anim, Some(&NSString::from_str(key)));
}

/// Fades `layer` in the way the bar's contents fade: nothing until 0.10 s into the grow, then
/// 0.12 s to full. `at` is how far into the grow it already is.
pub fn fade_in(layer: &CALayer, at: f64) { fade(layer, CONTENTS, 0.0, 1.0, FADE_DELAY - at, FADE_SECS); }

/// When the growing shape starts to leave, in seconds of grow. The contents are half in by then,
/// and the shape is gone at the grow's end: the parts stand alone, as an open bar always has.
pub const SHAPE_OUT: f64 = 0.16;

/// The bar's shape: one layer under the bar and the pill, shown only by its animations.
pub struct GrowLayers { shape: Retained<CALayer> }

impl GrowLayers {
    pub fn new(parent: &CALayer) -> GrowLayers {
        let shape = CALayer::new();
        named(&shape, "grow-shape");
        shape.setOpacity(0.0);
        shape.setCornerRadius(BAR_CORNER);
        shape.setBorderWidth(1.0);
        parent.insertSublayer_atIndex(&shape, 0);
        GrowLayers { shape }
    }

    /// Colors and the resting model: the bar's rect, always hidden. Only the animations show it,
    /// so an open bar keeps no box behind its parts once the grow has ended.
    pub fn place(&self, p: &Palette, bar: Rect) {
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        self.shape.setOpacity(0.0);
        self.shape.setBackgroundColor(Some(&cg(p.fill)));
        self.shape.setBorderColor(Some(&cg(p.border)));
        self.shape.setBounds(rect(0.0, 0.0, bar.2, bar.3));
        self.shape.setPosition(CGPoint::new(bar.0 + bar.2 / 2.0, bar.1 + bar.3 / 2.0));
        CATransaction::commit();
    }

    /// Starts the grow `at` seconds in: from the pill's rect to the bar's, and the contents' fade.
    pub fn grow(&self, pill: Rect, bar: Rect, at: f64, contents: &CALayer) {
        let ease = CAMediaTimingFunction::functionWithControlPoints(CURVE[0] as f32, CURVE[1] as f32, CURVE[2] as f32, CURVE[3] as f32);
        self.play(pill, bar, &ease, at, false);
        fade(&self.shape, SHOW, 1.0, 0.0, SHAPE_OUT - at, SECS - SHAPE_OUT);
        contents.removeAnimationForKey(&NSString::from_str(CONTENTS));
        fade_in(contents, at);
    }

    /// Starts the shrink from `from` seconds of grow: the same moves backward, held at the end
    /// until `clear`. The contents are gone at once.
    pub fn shrink(&self, pill: Rect, bar: Rect, from: f64, contents: &CALayer) {
        let ease = CAMediaTimingFunction::functionWithControlPoints(BACK_CURVE[0] as f32, BACK_CURVE[1] as f32, BACK_CURVE[2] as f32, BACK_CURVE[3] as f32);
        self.play(bar, pill, &ease, SECS - from, true);
        contents.removeAnimationForKey(&NSString::from_str(CONTENTS));
    }

    fn play(&self, a: Rect, b: Rect, ease: &CAMediaTimingFunction, offset: f64, keep: bool) {
        let (from_c, to_c) = if keep { (BAR_CORNER, CORNER) } else { (CORNER, BAR_CORNER) };
        let l = &*self.shape;
        run(l, SIZE, "bounds.size", &size(a), &size(b), ease, offset, keep);
        run(l, PLACE, "position", &middle(a), &middle(b), ease, offset, keep);
        run(l, CORNER_KEY, "cornerRadius", &number(from_c), &number(to_c), ease, offset, keep);
        if keep { run(l, SHOW, "opacity", &number(1.0), &number(1.0), ease, offset, keep); }
    }

    /// Takes every animation away: the shape is hidden again.
    pub fn clear(&self) { self.shape.removeAllAnimations(); }

    /// The shape's own layer, for tests.
    pub fn layer(&self) -> &CALayer { &self.shape }
}

/// Where the pill and the bar stand, in global points: the bar's column, the window's room, and
/// `seen`, the bar as drawn. The shape runs between the pill and `seen`, never the whole column.
#[derive(Clone, Copy, Debug)]
pub struct Placed { pub pill: Rect, pub bar: Rect, pub room: Rect, pub seen: Rect }

/// What one refresh must draw.
#[derive(Clone, Copy, Debug)]
pub struct Step {
    pub event: Event,
    /// The bar's column rect while its contents are drawn.
    pub card: Option<Rect>,
    /// The rect that takes clicks, and the one the window covers, while anything but the pill shows.
    pub take: Option<Rect>,
    pub room: Option<Rect>,
    pub pill: bool,
}

impl Step { pub fn entering(&self) -> bool { matches!(self.event, Event::Grow { .. }) } }

/// The state and the layers together: the app asks it what to draw and it plays the move.
pub struct Grower { state: Grow, layers: GrowLayers, last: Option<Placed> }

impl Grower {
    pub fn new(parent: &CALayer) -> Grower { Grower { state: Grow::default(), layers: GrowLayers::new(parent), last: None } }

    /// Follows `open` at `now` ms. While the bar shrinks, the last open rects stand in for it.
    pub fn step(&mut self, open: bool, now: f64, at: Placed) -> Step {
        let event = self.state.sync(open, now);
        if open { self.last = Some(at); }
        let held = self.last.unwrap_or(at);
        let big = self.state.window_is_bar();
        Step { event, card: open.then_some(at.bar), take: big.then_some(held.bar), room: big.then_some(held.room), pill: self.state.pill_drawn() }
    }

    /// Puts the shape and starts or ends its move. `origin` is the window's top-left.
    pub fn paint(&mut self, step: &Step, origin: (f64, f64), p: &Palette, contents: &CALayer) {
        let Some(last) = self.last else { return };
        let local = |r: Rect| (r.0 - origin.0, r.1 - origin.1, r.2, r.3);
        let (pill, bar) = (local(last.pill), local(last.seen));
        self.layers.place(p, bar);
        match step.event {
            Event::Grow { at } => self.layers.grow(pill, bar, at, contents),
            Event::Shrink { from } => self.layers.shrink(pill, bar, from, contents),
            // An ended grow shows nothing more: its animations go at the bar's next redraw.
            Event::Opened => { self.layers.clear(); contents.removeAnimationForKey(&NSString::from_str(CONTENTS)); }
            Event::Rested => self.layers.clear(),
            Event::None => {}
        }
    }

    /// The one wake to book: the end of a shrink.
    pub fn wake(&self) -> Option<f64> { self.state.wake() }

    /// A press at `p` is on the shape while it shrinks (the pill's own press is the app's).
    pub fn on_shape(&self, p: (f64, f64), now: f64) -> bool {
        let Some(last) = self.last else { return false };
        self.state.phase() == Phase::Shrinking && inside(grow_at(last.pill, last.seen, self.state.at(now)).rect, p)
    }

    pub fn layers(&self) -> &GrowLayers { &self.layers }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corner_column::open_in_place::bar_rect;
    use crate::native::card_layers::CardLayers;
    use crate::native::controller::Controller;
    use crate::native::palette::DARK;
    use crate::native::pill_layers::{canvas, PillLayers};
    use crate::native::rest_pill::pill_sizes::pill_at;
    use objc2_quartz_core::CAAnimation;

    const SCREEN: Rect = (0.0, 25.0, 1440.0, 805.0);

    /// The pill, the bar's layers and the grow in one offscreen tree, drawn the way the panel does.
    struct Rig { root: Retained<CALayer>, pill: PillLayers, card: CardLayers, grow: Grower, ctrl: Controller }

    impl Rig {
        fn new() -> Rig {
            let root = CALayer::new();
            root.setBounds(rect(0.0, 0.0, 1440.0, 900.0));
            let top = canvas(&root, 1440.0, 900.0);
            Rig { pill: PillLayers::new(&top), card: CardLayers::new(&top), grow: Grower::new(&top), ctrl: Controller::new(false), root }
        }

        fn show(&mut self, now: f64) -> Step {
            let pill = pill_at(690.0, 600.0);
            // Sized the way the app sizes it, so the shape's far end is the bar this state really draws.
            if self.ctrl.card.active { self.ctrl.fit_bar(); self.card.footer_h = self.ctrl.footer.height(); self.card.layout(&self.ctrl.card, &self.ctrl.thread, &DARK, 640.0); }
            let bar = bar_rect(pill, SCREEN, self.card.card_h);
            let at = Placed { pill, bar, room: bar_rect(pill, SCREEN, self.card.card_h + 40.0), seen: self.card.bar_box(bar, &self.ctrl.footer) };
            let step = self.grow.step(self.ctrl.card.active, now, at);
            self.pill.held_back = !step.pill;
            self.pill.render(&mut self.ctrl, &DARK, pill, now);
            if step.card.is_none() { self.card.clear(); }
            self.grow.paint(&step, (0.0, 0.0), &DARK, self.card.contents_layer());
            step
        }

        fn pill_hidden(&self) -> bool { self.pill.view().body.isHidden() }
    }

    fn keys(layer: &CALayer) -> Vec<String> {
        layer.animationKeys().map(|k| k.iter().map(|s| s.to_string()).collect()).unwrap_or_default()
    }

    fn basic(layer: &CALayer, key: &str) -> Retained<CABasicAnimation> {
        let anim: Retained<CAAnimation> = unsafe { layer.animationForKey(&NSString::from_str(key)) }.unwrap_or_else(|| panic!("no animation {key}"));
        anim.downcast::<CABasicAnimation>().ok().expect("a basic animation")
    }

    fn size_of(anim: &CABasicAnimation, from: bool) -> (f64, f64) {
        let v = if from { anim.fromValue() } else { anim.toValue() }.expect("a value");
        let s = unsafe { v.downcast::<NSValue>().ok().expect("a size").sizeValue() };
        (s.width, s.height)
    }

    fn count(layer: &CALayer) -> usize {
        1 + unsafe { layer.sublayers() }.map(|s| s.iter().map(|l| count(&l)).sum()).unwrap_or(0)
    }

    #[test]
    fn opening_the_bar_plays_the_grow_and_not_the_old_rise() {
        for spoken in [false, true] {
            let mut rig = Rig::new();
            rig.show(0.0);
            assert!(keys(rig.grow.layers().layer()).is_empty() && !rig.pill_hidden(), "nothing plays at rest");
            if spoken { rig.ctrl.handle_message(&serde_json::json!({"type": "reply_card", "text": "Hello there."}), 10.0) } else { rig.ctrl.click_down(10.0) }
            assert!(rig.show(10.0).entering(), "the bar opens");
            let shape = rig.grow.layers().layer();
            for key in [SIZE, PLACE, CORNER_KEY] {
                assert_eq!(basic(shape, key).duration(), 0.24, "{key} takes 0.24 s");
            }
            assert_eq!(size_of(&basic(shape, SIZE), true), (90.0, 36.0), "the size starts as the pill");
            assert_eq!(size_of(&basic(shape, SIZE), false), (348.0, 76.0), "and ends as the bar as drawn, with or without a reply above it");
            let corner = |from: bool| { let a = basic(shape, CORNER_KEY); let v = if from { a.fromValue() } else { a.toValue() }.unwrap(); v.downcast::<NSNumber>().ok().unwrap().as_f64() };
            assert_eq!((corner(true), corner(false)), (18.0, 22.0), "the corner goes 18 to 22");
            rig.show(100.0);
            let shape = rig.grow.layers().layer();
            assert_eq!(shape.opacity(), 0.0, "the open bar keeps no box behind its parts: the shape shows only while it moves");
            let show = basic(shape, SHOW);
            let shown = |from: bool| { let v = if from { show.fromValue() } else { show.toValue() }.unwrap(); v.downcast::<NSNumber>().ok().unwrap().as_f64() };
            assert_eq!((shown(true), shown(false), show.duration()), (1.0, 0.0, SECS - SHAPE_OUT), "the shape leaves by the grow's end");
            assert!(unsafe { *show.fillMode() != *kCAFillModeForwards }, "and nothing holds it on screen after that");
            for key in [SIZE, PLACE, CORNER_KEY] { assert!(unsafe { *basic(shape, key).fillMode() != *kCAFillModeForwards }, "{key} is not held either"); }
            let contents = keys(rig.card.contents_layer());
            assert_eq!(contents, [CONTENTS], "the contents fade and nothing else");
            assert!(rig.pill_hidden(), "the pill is not drawn under the growing bar");
            assert!(matches!(rig.show(400.0).event, Event::Opened) && rig.grow.wake().is_none(), "the next redraw after the grow's end, with no wake booked for it");
            assert!(keys(rig.grow.layers().layer()).is_empty() && keys(rig.card.contents_layer()).is_empty(), "takes the ended grow's animations away");
            assert_eq!(rig.grow.layers().layer().opacity(), 0.0, "and the shape stays hidden");
            for text in [include_str!("../card_layers.rs"), include_str!("../pill_layers.rs"), include_str!("../footer/type_field.rs")] {
                for old in [["slide", "_in"].concat(), ["enter", "-slide"].concat(), "ENTER_RISE".to_string()] { assert!(!text.contains(&old), "{old} is still used"); }
            }
        }
        println!("opening the bar plays the grow and not the old rise: ok");
    }

    #[test]
    fn shutting_the_bar_plays_the_shrink_and_then_shows_the_pill() {
        let mut rig = Rig::new();
        rig.ctrl.click_down(0.0);
        rig.show(0.0);
        rig.show(300.0);
        rig.ctrl.escape(400.0);
        let step = rig.show(400.0);
        let shape = rig.grow.layers().layer();
        assert!(matches!(step.event, Event::Shrink { .. }) && step.card.is_none(), "the shrink starts and the contents are gone");
        for key in [SIZE, PLACE, CORNER_KEY] { assert_eq!(basic(shape, key).duration(), 0.24); }
        assert_eq!((size_of(&basic(shape, SIZE), true), size_of(&basic(shape, SIZE), false)), ((348.0, 76.0), (90.0, 36.0)), "from the bar as drawn to the pill");
        for now in [401.0, 500.0, 639.0] {
            let step = rig.show(now);
            assert!(rig.pill_hidden() && step.room.is_some() && step.take.is_some() && !step.pill, "at {now} the pill stays undrawn and the window keeps the bar's size");
        }
        let step = rig.show(640.0);
        assert!(!rig.pill_hidden() && step.room.is_none() && step.take.is_none() && step.pill, "at the end the pill is drawn and the window goes back");
        assert!(keys(rig.grow.layers().layer()).is_empty(), "the animations are taken away");
        // A finished spoken answer keeps its old 0.3 s "fading" mark after it is shut. The shrink
        // is 0.24 s: the pill is drawn at the shrink's end, not 0.06 s later with nothing between.
        let mut rig = Rig::new();
        rig.ctrl.handle_message(&serde_json::json!({"state": "speaking"}), 1000.0);
        rig.ctrl.handle_message(&serde_json::json!({"type": "reply_card", "text": "The spoken answer."}), 1010.0);
        rig.show(1010.0);
        rig.ctrl.handle_message(&serde_json::json!({"state": "idle"}), 2000.0);
        rig.ctrl.advance(2100.0);
        rig.show(2100.0);
        rig.ctrl.handle_message(&serde_json::json!({"type": "card_dismiss"}), 3000.0);
        assert!(rig.ctrl.card.fading && matches!(rig.show(3000.0).event, Event::Shrink { .. }) && rig.pill_hidden(), "the shut spoken bar shrinks");
        assert!(rig.show(3240.0).pill && rig.ctrl.card.fading && !rig.pill_hidden(), "and the pill is drawn when the shrink ends");
        let app = include_str!("../app.rs");
        assert!(app.contains("step.room") && app.contains("self.pill.held_back = !step.pill"), "the app sizes the window and the pill from the step");
        println!("shutting the bar plays the shrink and then shows the pill: ok");
    }

    #[test]
    fn a_grow_and_a_shrink_leave_no_layer_behind() {
        let mut rig = Rig::new();
        rig.show(0.0);
        let before = count(&rig.root);
        for round in 0..3 {
            let t = 1000.0 * round as f64;
            rig.ctrl.click_down(t);
            rig.show(t);
            rig.show(t + 300.0);
            rig.ctrl.escape(t + 400.0);
            rig.show(t + 400.0);
            rig.show(t + 700.0);
            assert!(!rig.pill_hidden(), "round {round}: the pill is back");
            assert_eq!(count(&rig.root), before, "round {round}: the same layers");
        }
        println!("a grow and a shrink leave no layer behind: ok");
    }
}
