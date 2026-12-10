//! Core Animation layers for the pill capsule: body, idle dash, label, 7 bars and 3 dots.
//! Colors come only from the gray palette, so every drawn pixel is gray. The capsule's
//! center is pinned to the slot center and every mark is a child of the capsule, laid out
//! around that center, so nothing slides when the window changes size.

use super::controller::Controller;
use super::palette::{dot_pulse, move_glow, pill_colors, Gray, Palette};
use super::Rect;
use objc2::rc::{autoreleasepool, Retained};
use objc2::runtime::AnyObject;
use objc2::AnyThread;
use objc2_app_kit::{NSFont, NSFontAttributeName};
use objc2_core_foundation::{CFAttributedString, CFRange, CFRetained, CFType, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{CGColor, CGMutablePath, CGPath};
use objc2_core_text::CTFramesetter;
use objc2_foundation::{NSAttributedString, NSDictionary, NSNumber, NSString};
use objc2_quartz_core::{
    kCAAlignmentCenter, CABasicAnimation, CALayer, CAMediaTiming, CAMediaTimingFunction, CAShapeLayer, CATextLayer, CATransaction,
};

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

const BAR_W: f64 = 2.5;
const BAR_GAP: f64 = 3.5;
const DOT: f64 = 4.5;
const DOT_GAP: f64 = 5.0;
const HALO_STEPS: usize = 12;

pub struct PillLayers {
    ring: Retained<CALayer>,
    halo: Vec<Retained<CALayer>>,
    capsule: Retained<CALayer>,
    dash: Retained<CALayer>,
    label: Retained<CATextLayer>,
    bars: Vec<Retained<CALayer>>,
    dots: Vec<Retained<CALayer>>,
    last_size: (f64, f64),
    last_label: String,
    last_mono: Option<bool>,
}

impl PillLayers {
    pub fn new(root: &CALayer) -> PillLayers {
        // Move mode glow, as the old CSS drew it: a soft halo plus a thin ring.
        // The halo is stacked capsules, not a layer shadow, so snapshots and the screen agree.
        let halo: Vec<Retained<CALayer>> = (0..HALO_STEPS).map(|_| { let l = CALayer::new(); l.setHidden(true); named(&l, "halo"); root.addSublayer(&l); l }).collect();
        let ring = CALayer::new();
        ring.setHidden(true);
        named(&ring, "ring");
        root.addSublayer(&ring);
        let capsule = CALayer::new();
        capsule.setBorderWidth(1.0);
        named(&capsule, "capsule");
        root.addSublayer(&capsule);
        // The marks are children of the capsule, so they can never part from it.
        let dash = CALayer::new();
        dash.setCornerRadius(1.0);
        dash.setOpacity(0.6);
        named(&dash, "dash");
        capsule.addSublayer(&dash);
        let label = CATextLayer::new();
        label.setAlignmentMode(unsafe { kCAAlignmentCenter });
        named(&label, "label");
        capsule.addSublayer(&label);
        let make = |n: usize, radius: f64| -> Vec<Retained<CALayer>> {
            (0..n).map(|_| { let l = CALayer::new(); l.setCornerRadius(radius); capsule.addSublayer(&l); l }).collect()
        };
        let bars = make(7, BAR_W / 2.0);
        let dots = make(3, DOT / 2.0);
        for (group, name) in [(&bars, "bar"), (&dots, "dot")] { for l in group { named(l, name); } }
        PillLayers { ring, halo, capsule, dash, label, bars, dots, last_size: (0.0, 0.0), last_label: String::new(), last_mono: None }
    }

    pub fn set_scale(&self, scale: f64) {
        for l in [&*self.ring, &*self.capsule, &*self.dash, &**self.label] { l.setContentsScale(scale); }
        for l in self.bars.iter().chain(self.dots.iter()).chain(self.halo.iter()) { l.setContentsScale(scale); }
    }

    /// Draws one frame. `slot` is the 160x32 pill slot in window coordinates.
    pub fn render(&mut self, ctrl: &mut Controller, p: &Palette, slot: Rect, now: f64) {
        let (w, h) = ctrl.size();
        let state = ctrl.visual_state().to_string();
        let (fill, border, mark) = pill_colors(p, &state, ctrl.hovered, ctrl.move_mode);
        let (cx, cy) = (slot.0 + slot.2 / 2.0, slot.1 + slot.3 / 2.0);
        let resized = (w, h) != self.last_size;
        self.last_size = (w, h);

        // The center is pinned with animations off. Only the size may animate, and the
        // bounds keep (0, 0) at the center, so the pill grows evenly around its spot.
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        self.capsule.setPosition(CGPoint::new(cx, cy));
        self.render_glow(ctrl.move_mode, p, (cx, cy, w, h), now);
        self.dash.setHidden(!ctrl.dash());
        self.dash.setFrame(rect(-6.0, -1.0, 12.0, 2.0));
        self.dash.setBackgroundColor(Some(&cg(mark)));
        self.render_label(ctrl, mark);
        self.render_bars(ctrl, mark, now);
        self.render_dots(&state, ctrl.move_mode, mark, now);
        CATransaction::commit();

        CATransaction::begin();
        CATransaction::setDisableActions(!resized);
        CATransaction::setAnimationDuration(0.24);
        self.capsule.setBounds(rect(-w / 2.0, -h / 2.0, w, h));
        self.capsule.setCornerRadius(h / 2.0);
        self.capsule.setBackgroundColor(Some(&cg(fill)));
        self.capsule.setBorderColor(Some(&cg(border)));
        CATransaction::commit();
    }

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
        self.ring.setCornerRadius(h / 2.0 + i);
        self.ring.setBackgroundColor(Some(&cg(tone(p.glow.alpha * (0.714 + 0.43 * k)))));
        // CSS `0 0 blur spread`: the capsule grown by spread, faded by a Gaussian with sigma blur/2.
        let (spread, sigma, alpha) = (4.0 + 6.0 * k, blur / 2.0, p.glow.alpha * (1.0 + 0.43 * k));
        let fade = |t: f64| alpha / (1.0 + (1.702 * t / sigma).exp());
        let step = 4.0 * sigma / HALO_STEPS as f64;
        let edge = |j: usize| -2.0 * sigma + (j as f64 + 1.0) * step;
        for (j, l) in self.halo.iter().enumerate() {
            let a = fade(edge(j) - step / 2.0) - if j + 1 < HALO_STEPS { fade(edge(j + 1) - step / 2.0) } else { 0.0 };
            let e = (spread + edge(j)).max(-h / 2.0 + 0.5);
            l.setFrame(rect(cx - w / 2.0 - e, cy - h / 2.0 - e, w + 2.0 * e, h + 2.0 * e));
            l.setCornerRadius(h / 2.0 + e);
            l.setBackgroundColor(Some(&cg(tone(a))));
        }
    }

    fn render_label(&mut self, ctrl: &Controller, mark: Gray) {
        let text = ctrl.label();
        self.label.setHidden(text.is_empty());
        if text.is_empty() { return; }
        let mono = ctrl.state == "timer";
        if self.last_mono != Some(mono) {
            let font = if mono {
                NSFont::monospacedDigitSystemFontOfSize_weight(11.0, 0.23)
            } else {
                NSFont::systemFontOfSize_weight(11.0, 0.23)
            };
            set_font(&self.label, &font);
            self.last_mono = Some(mono);
        }
        if text != self.last_label { set_text(&self.label, &text); self.last_label = text; }
        self.label.setForegroundColor(Some(&cg(mark)));
        self.label.setFrame(rect(-44.0, -7.5, 88.0, 15.0));
    }

    fn render_bars(&mut self, ctrl: &mut Controller, mark: Gray, now: f64) {
        let show = ctrl.bar_count() == 7;
        let reactive = ctrl.reactive() || ctrl.visual_state() == "speaking";
        let frame = if show { Some(ctrl.bars.step(now, reactive)) } else { None };
        let total = 7.0 * BAR_W + 6.0 * BAR_GAP;
        for (i, bar) in self.bars.iter().enumerate() {
            bar.setHidden(!show);
            let Some(f) = frame else { continue };
            let bh = f.heights[i];
            bar.setFrame(rect(-total / 2.0 + i as f64 * (BAR_W + BAR_GAP), -bh / 2.0, BAR_W, bh));
            bar.setBackgroundColor(Some(&cg(mark)));
            bar.setOpacity(f.opacity as f32);
        }
    }

    fn render_dots(&mut self, state: &str, move_mode: bool, mark: Gray, now: f64) {
        let show = state == "thinking" && !move_mode;
        let total = 3.0 * DOT + 2.0 * DOT_GAP;
        for (i, dot) in self.dots.iter().enumerate() {
            dot.setHidden(!show);
            if !show { continue; }
            let (scale, opacity) = dot_pulse(i, now);
            let d = DOT * scale;
            let x = -total / 2.0 + i as f64 * (DOT + DOT_GAP) + DOT / 2.0;
            dot.setFrame(rect(x - d / 2.0, -d / 2.0, d, d));
            dot.setCornerRadius(d / 2.0);
            dot.setBackgroundColor(Some(&cg(mark)));
            dot.setOpacity(opacity as f32);
        }
    }
}
