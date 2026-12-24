//! Core Animation layers for the resting pill (drawn by `rest_pill::pill_draw`), plus the
//! drawing helpers every other layer file uses.

use super::controller::Controller;
use super::palette::{Gray, Palette};
use super::rest_pill::pill_draw::{is_solid, look, PillView};
use super::Rect;
use objc2::rc::{autoreleasepool, Retained};
use objc2::runtime::AnyObject;
use objc2::AnyThread;
use objc2_app_kit::{NSFont, NSFontAttributeName};
use objc2_core_foundation::{CFAttributedString, CFRange, CFRetained, CFType, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{CGColor, CGMutablePath, CGPath};
use objc2_core_text::CTFramesetter;
use objc2_foundation::{NSAttributedString, NSDictionary, NSNumber, NSString};
use objc2_quartz_core::{kCAAlignmentRight, kCAFillModeForwards, kCALineCapRound, kCALineJoinRound, CABasicAnimation, CALayer, CAMediaTiming, CAMediaTimingFunction, CAShapeLayer, CATextLayer, CATransaction};

pub fn cg(g: Gray) -> CFRetained<CGColor> { CGColor::new_srgb(g.level, g.level, g.level, g.alpha) }

pub fn rect(x: f64, y: f64, w: f64, h: f64) -> CGRect { CGRect::new(CGPoint::new(x, y), CGSize::new(w, h)) }

/// Names a layer, so the anchor probe can find it and say which layers animate.
pub fn named(layer: &CALayer, name: &str) { layer.setName(Some(&NSString::from_str(name))); }

/// Plays an entrance on `layer`: a short slide from `dy` points away plus a fade in. An
/// explicit animation with its own start values, so it never depends on window resizing.
pub fn slide_in(layer: &CALayer, dy: f64) {
    let ease = CAMediaTimingFunction::functionWithControlPoints(0.22, 1.0, 0.36, 1.0);
    for (key, path, from, secs) in [("enter-slide", "transform.translation.y", dy, 0.30), ("enter-fade", "opacity", 0.0, 0.20)] {
        let anim = CABasicAnimation::animationWithKeyPath(Some(&NSString::from_str(path)));
        let from = NSNumber::new_f64(from);
        unsafe { anim.setFromValue(Some(&from)) };
        anim.setTimingFunction(Some(&ease));
        anim.setDuration(secs);
        layer.addAnimation_forKey(&anim, Some(&NSString::from_str(key)));
    }
}

extern "C" {
    /// The screen's own clock, in seconds.
    fn CACurrentMediaTime() -> f64;
}

/// A shade that sweeps across a box from its left side: a layer that cuts at its own right
/// edge, holding one fill in the box's rounded shape. Nothing of it shows until it is sized.
pub fn sweep_layer(parent: &CALayer) -> Retained<CALayer> {
    let (cut, fill) = (CALayer::new(), CALayer::new());
    cut.setAnchorPoint(CGPoint::new(0.0, 0.0));
    cut.setMasksToBounds(true);
    cut.addSublayer(&fill);
    parent.addSublayer(&cut);
    cut
}

/// Sizes a sweep to the box `area` with corners of `radius`, in `color`, shown `share` of the way across.
pub fn set_sweep(cut: &CALayer, (x, y, w, h): Rect, radius: f64, color: Gray, share: f64) {
    cut.setFrame(rect(x, y, w * share, h));
    let Some(fill) = unsafe { cut.sublayers() }.and_then(|s| s.firstObject()) else { return };
    fill.setFrame(rect(0.0, 0.0, w, h));
    fill.setCornerRadius(radius);
    fill.setBackgroundColor(Some(&cg(color)));
}

/// Hands one stretch of `layer`'s width to the screen: after `rest` seconds it goes from
/// `from` to `to` points in `secs` at an even pace, then is held there. The screen draws
/// every step itself, so no timer of the app is involved. `None` takes the stretch away again.
pub fn run_width(layer: &CALayer, run: Option<(f64, f64, f64, f64)>) {
    let key = NSString::from_str("width-run");
    layer.removeAnimationForKey(&key);
    let Some((from, to, rest, secs)) = run else { return };
    let anim = CABasicAnimation::animationWithKeyPath(Some(&NSString::from_str("bounds.size.width")));
    unsafe {
        anim.setFromValue(Some(&NSNumber::new_f64(from)));
        anim.setToValue(Some(&NSNumber::new_f64(to)));
        anim.setFillMode(kCAFillModeForwards);
        anim.setBeginTime(layer.convertTime_fromLayer(CACurrentMediaTime(), None) + rest);
    }
    anim.setDuration(secs.max(0.001));
    anim.setRemovedOnCompletion(false);
    layer.addAnimation_forKey(&anim, Some(&key));
}

/// The top-left drawing layer, added under the hosted root. AppKit resets
/// `geometryFlipped` on a view's own root layer, so the flip lives on this child.
pub fn canvas(root: &CALayer, w: f64, h: f64) -> Retained<CALayer> {
    let canvas = CALayer::new();
    canvas.setGeometryFlipped(true);
    named(&canvas, "canvas");
    canvas.setFrame(rect(0.0, 0.0, w, h));
    root.addSublayer(&canvas);
    canvas
}

/// A rectangle path with one radius per corner: top-left, top-right, bottom-right, bottom-left.
pub fn rounded_path(x: f64, y: f64, w: f64, h: f64, radii: [f64; 4]) -> CFRetained<CGMutablePath> {
    let [tl, tr, br, bl] = radii;
    let path = CGMutablePath::new();
    let none = std::ptr::null();
    unsafe {
        CGMutablePath::move_to_point(Some(&path), none, x + tl, y);
        CGMutablePath::add_arc_to_point(Some(&path), none, x + w, y, x + w, y + h, tr);
        CGMutablePath::add_arc_to_point(Some(&path), none, x + w, y + h, x, y + h, br);
        CGMutablePath::add_arc_to_point(Some(&path), none, x, y + h, x, y, bl);
        CGMutablePath::add_arc_to_point(Some(&path), none, x, y, x + w, y, tl);
        CGMutablePath::close_subpath(Some(&path));
    }
    path
}

pub fn as_path(path: &CGMutablePath) -> &CGPath { path }

/// One path made of plain line segments.
pub fn lines(runs: &[&[(f64, f64)]]) -> CFRetained<CGMutablePath> {
    let path = CGMutablePath::new();
    for run in runs {
        for (i, &(x, y)) in run.iter().enumerate() {
            unsafe {
                if i == 0 { CGMutablePath::move_to_point(Some(&path), std::ptr::null(), x, y) }
                else { CGMutablePath::add_line_to_point(Some(&path), std::ptr::null(), x, y) }
            }
        }
    }
    path
}

pub fn text_layer(parent: &CALayer, font: &NSFont, scale: f64) -> Retained<CATextLayer> {
    let layer = CATextLayer::new();
    set_font(&layer, font);
    layer.setWrapped(true);
    layer.setContentsScale(scale);
    parent.addSublayer(&layer);
    layer
}

pub fn shape(parent: &CALayer) -> Retained<CAShapeLayer> {
    let layer = CAShapeLayer::new();
    layer.setLineWidth(1.0);
    parent.addSublayer(&layer);
    layer
}

/// One line of text that never wraps, right-aligned in its frame when `right`.
pub fn line_text(parent: &CALayer, font: &NSFont, scale: f64, right: bool) -> Retained<CATextLayer> {
    let t = text_layer(parent, font, scale);
    t.setWrapped(false);
    if right { t.setAlignmentMode(unsafe { kCAAlignmentRight }); }
    t
}

/// A shape drawn as a line `width` points thick with round ends and joins, and no fill.
pub fn round_stroke(parent: &CALayer, width: f64) -> Retained<CAShapeLayer> {
    let s = shape(parent);
    s.setLineWidth(width);
    s.setLineCap(unsafe { kCALineCapRound });
    s.setLineJoin(unsafe { kCALineJoinRound });
    s.setFillColor(None);
    s
}

/// Text size from Core Text, the same engine CATextLayer draws with.
pub fn measure(text: &str, font: &NSFont, max_w: f64) -> (f64, f64) {
    if text.is_empty() { return (0.0, 0.0); }
    autoreleasepool(|_| {
        let key: &NSString = unsafe { NSFontAttributeName };
        let value: &AnyObject = font;
        let attrs = NSDictionary::from_slices(&[key], &[value]);
        let s = NSString::from_str(text);
        let attr = unsafe { NSAttributedString::initWithString_attributes(NSAttributedString::alloc(), &s, Some(&attrs)) };
        let cf: &CFAttributedString = unsafe { &*(Retained::as_ptr(&attr) as *const CFAttributedString) };
        let setter = unsafe { CTFramesetter::with_attributed_string(cf) };
        let size = unsafe {
            setter.suggest_frame_size_with_constraints(CFRange { location: 0, length: 0 }, None, CGSize::new(max_w, 1.0e6), std::ptr::null_mut())
        };
        (size.width.ceil() + 1.0, size.height.ceil() + 1.0)
    })
}

/// Sets the font of a text layer from an NSFont, which is toll-free bridged to CTFont.
pub fn set_font(layer: &CATextLayer, font: &NSFont) {
    let cf: &CFType = unsafe { &*(font as *const NSFont as *const CFType) };
    unsafe { layer.setFont(Some(cf)) };
    layer.setFontSize(font.pointSize());
}

pub fn set_text(layer: &CATextLayer, text: &str) {
    let s = NSString::from_str(text);
    unsafe { layer.setString(Some(&s)) };
}

pub struct PillLayers {
    /// The pill; its body layer keeps the name "capsule" for the anchor probe.
    view: PillView,
}

impl PillLayers {
    pub fn new(root: &CALayer) -> PillLayers { PillLayers { view: PillView::new(root, 2.0) } }

    pub fn set_scale(&mut self, scale: f64) { self.view.set_scale(scale); }

    /// Draws one frame. `slot` is the 60x24 pill in window coordinates.
    pub fn render(&mut self, ctrl: &mut Controller, p: &Palette, slot: Rect, _now: f64) {
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        self.view.apply(look(p, is_solid(ctrl)), (slot.0, slot.1));
        self.view.show(!ctrl.card.visible());
        CATransaction::commit();
    }

    /// The pill's layers, for tests and probes.
    pub fn view(&self) -> &PillView { &self.view }
}
