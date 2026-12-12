//! Core Animation layers for the robot character: its picture, the move mode glow and a
//! small antenna mark for the voice state. The picture is pinned to the slot and the mark
//! is its child, so nothing slides when the window changes size. Drawing helpers live here too.

use super::controller::Controller;
use super::palette::{move_glow, Gray, Palette};
use super::robot_art::RobotArt;
use super::Rect;
use objc2::rc::{autoreleasepool, Retained};
use objc2::runtime::AnyObject;
use objc2::AnyThread;
use objc2_app_kit::{NSFont, NSFontAttributeName};
use objc2_core_foundation::{CFAttributedString, CFRange, CFRetained, CFType, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{CGColor, CGMutablePath, CGPath};
use objc2_core_text::CTFramesetter;
use objc2_foundation::{NSAttributedString, NSDictionary, NSNumber, NSString};
use objc2_quartz_core::{CABasicAnimation, CALayer, CAMediaTiming, CAMediaTimingFunction, CAShapeLayer, CATextLayer, CATransaction};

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

const HALO_STEPS: usize = 12;
const GLOW_RADIUS: f64 = 24.0;
const SLOT_W: f64 = 74.0;
const SLOT_H: f64 = 97.0;

pub struct PillLayers {
    ring: Retained<CALayer>,
    halo: Vec<Retained<CALayer>>,
    /// The robot, drawn from its svg. Its holder layer keeps the name "capsule" for the anchor probe.
    robot: RobotArt,
}

impl PillLayers {
    pub fn new(root: &CALayer) -> PillLayers {
        // Move mode glow: a soft halo plus a thin ring around the robot.
        // The halo is stacked rounded rectangles, not a layer shadow, so snapshots and the screen agree.
        let halo: Vec<Retained<CALayer>> = (0..HALO_STEPS).map(|_| { let l = CALayer::new(); l.setHidden(true); named(&l, "halo"); root.addSublayer(&l); l }).collect();
        let ring = CALayer::new();
        ring.setHidden(true);
        named(&ring, "ring");
        root.addSublayer(&ring);
        let robot = RobotArt::new(SLOT_W, SLOT_H, 2.0);
        root.addSublayer(robot.root());
        PillLayers { ring, halo, robot }
    }

    pub fn set_scale(&mut self, scale: f64) {
        self.ring.setContentsScale(scale);
        for l in &self.halo { l.setContentsScale(scale); }
        // The robot redraws itself only when the pixels per point really change.
        self.robot.set_scale(scale);
    }

    /// Draws one frame. `slot` is the 74x97 robot slot in window coordinates.
    pub fn render(&mut self, ctrl: &mut Controller, p: &Palette, slot: Rect, now: f64) {
        // Move mode shows its own glow, so the antenna cap rests then.
        let state = if ctrl.move_mode { "idle".to_string() } else { ctrl.visual_state().to_string() };
        let (cx, cy) = (slot.0 + slot.2 / 2.0, slot.1 + slot.3 / 2.0);
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        self.robot.root().setBounds(rect(0.0, 0.0, slot.2, slot.3));
        self.robot.root().setPosition(CGPoint::new(cx, cy));
        self.robot.set_state(&state);
        self.render_glow(ctrl.move_mode, p, (cx, cy, slot.2, slot.3), now);
        CATransaction::commit();
    }

    /// The robot, for tests and probes.
    pub fn robot(&self) -> &RobotArt { &self.robot }

    /// CSS parity: `0 0 0 3px glow*.71, 0 0 20px 4px glow` breathing to
    /// `0 0 0 5px glow*1.14, 0 0 30px 10px glow*1.43` over 1.8 s.
    fn render_glow(&mut self, on: bool, p: &Palette, (cx, cy, w, h): (f64, f64, f64, f64), now: f64) {
        self.ring.setHidden(!on);
        for l in &self.halo { l.setHidden(!on); }
        if !on { return; }
        let (_, blur) = move_glow(now);
        let k = (blur - 20.0) / 10.0;
        let tone = |alpha: f64| Gray { level: p.glow.level, alpha: alpha.clamp(0.0, 1.0) };
        let i = 3.0 + 2.0 * k;
        self.ring.setFrame(rect(cx - w / 2.0 - i, cy - h / 2.0 - i, w + 2.0 * i, h + 2.0 * i));
        self.ring.setCornerRadius(GLOW_RADIUS + i);
        self.ring.setBackgroundColor(Some(&cg(tone(p.glow.alpha * (0.714 + 0.43 * k)))));
        // CSS `0 0 blur spread`: the robot box grown by spread, faded by a Gaussian with sigma blur/2.
        let (spread, sigma, alpha) = (1.6 + 2.4 * k, blur / 2.0, p.glow.alpha * (1.0 + 0.43 * k));
        let fade = |t: f64| alpha / (1.0 + (1.702 * t / sigma).exp());
        let step = 4.0 * sigma / HALO_STEPS as f64;
        let edge = |j: usize| -2.0 * sigma + (j as f64 + 1.0) * step;
        for (j, l) in self.halo.iter().enumerate() {
            let a = fade(edge(j) - step / 2.0) - if j + 1 < HALO_STEPS { fade(edge(j + 1) - step / 2.0) } else { 0.0 };
            let e = (spread + edge(j)).max(-w.min(h) / 2.0 + 0.5);
            l.setFrame(rect(cx - w / 2.0 - e, cy - h / 2.0 - e, w + 2.0 * e, h + 2.0 * e));
            l.setCornerRadius((GLOW_RADIUS + e).max(1.0));
            l.setBackgroundColor(Some(&cg(tone(a))));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2_core_graphics::{kCGColorSpaceSRGB, CGBitmapContextGetData, CGColorSpace, CGContext, CGImageAlphaInfo};
    use std::ffi::c_void;
    use std::ptr::NonNull;

    extern "C-unwind" {
        fn CGBitmapContextCreate(data: *mut c_void, w: usize, h: usize, bpc: usize, bpr: usize, space: Option<&CGColorSpace>, info: u32) -> Option<NonNull<CGContext>>;
    }

    /// Renders `root` (74 x 97 points) at 2x and returns the first row holding any visible pixel.
    fn first_visible_row(root: &CALayer) -> Option<usize> {
        let (w, h) = (148, 194);
        let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB })).unwrap();
        let ctx = unsafe { CGBitmapContextCreate(std::ptr::null_mut(), w, h, 8, w * 4, Some(&space), CGImageAlphaInfo::PremultipliedLast.0) }.unwrap();
        let ctx = unsafe { CFRetained::from_raw(ctx) };
        CGContext::scale_ctm(Some(&ctx), 2.0, 2.0);
        root.renderInContext(&ctx);
        let data = unsafe { std::slice::from_raw_parts(CGBitmapContextGetData(Some(&ctx)) as *const u8, w * h * 4) };
        // The bitmap has row 0 at the bottom of the layer space only if the picture is upside down.
        data.chunks(w * 4).position(|row| row.chunks(4).any(|px| px[3] > 8))
    }

    #[test]
    fn the_robot_draws_upright_under_the_flipped_canvas() {
        let root = CALayer::new();
        root.setFrame(rect(0.0, 0.0, 74.0, 97.0));
        let flipped = canvas(&root, 74.0, 97.0);
        let layers = PillLayers::new(&flipped);
        layers.robot.root().setBounds(rect(0.0, 0.0, 74.0, 97.0));
        layers.robot.root().setPosition(CGPoint::new(37.0, 48.5));
        let drawn = first_visible_row(&root).expect("the robot draws something");
        assert!(drawn < 12, "the antenna should start at the top: first visible row {drawn}");
    }
}
