//! Core Animation layers for the pill capsule: body, idle dash, label, 7 bars and 3 dots.
//! Colors come only from the gray palette, so every drawn pixel is gray.

use super::controller::Controller;
use super::palette::{dot_pulse, move_glow, pill_colors, Gray, Palette};
use super::Rect;
use objc2::rc::Retained;
use objc2_app_kit::NSFont;
use objc2_core_foundation::{CFRetained, CFType, CGPoint, CGRect, CGSize};
use objc2_core_graphics::CGColor;
use objc2_foundation::NSString;
use objc2_quartz_core::{kCAAlignmentCenter, CALayer, CATextLayer, CATransaction};

pub fn cg(g: Gray) -> CFRetained<CGColor> { CGColor::new_srgb(g.level, g.level, g.level, g.alpha) }

pub fn rect(x: f64, y: f64, w: f64, h: f64) -> CGRect { CGRect::new(CGPoint::new(x, y), CGSize::new(w, h)) }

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

pub struct PillLayers {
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
        let capsule = CALayer::new();
        capsule.setBorderWidth(1.0);
        capsule.setShadowOffset(CGSize::new(0.0, 0.0));
        root.addSublayer(&capsule);
        let dash = CALayer::new();
        dash.setCornerRadius(1.0);
        dash.setOpacity(0.6);
        root.addSublayer(&dash);
        let label = CATextLayer::new();
        label.setAlignmentMode(unsafe { kCAAlignmentCenter });
        root.addSublayer(&label);
        let make = |n: usize, radius: f64| -> Vec<Retained<CALayer>> {
            (0..n).map(|_| { let l = CALayer::new(); l.setCornerRadius(radius); root.addSublayer(&l); l }).collect()
        };
        let bars = make(7, BAR_W / 2.0);
        let dots = make(3, DOT / 2.0);
        PillLayers { capsule, dash, label, bars, dots, last_size: (0.0, 0.0), last_label: String::new(), last_mono: None }
    }

    pub fn set_scale(&self, scale: f64) {
        for l in [&*self.capsule, &*self.dash, &**self.label] { l.setContentsScale(scale); }
        for l in self.bars.iter().chain(self.dots.iter()) { l.setContentsScale(scale); }
    }

    /// Draws one frame. `slot` is the 160x32 pill slot in window coordinates.
    pub fn render(&mut self, ctrl: &mut Controller, p: &Palette, slot: Rect, now: f64) {
        let (w, h) = ctrl.size();
        let state = ctrl.visual_state().to_string();
        let (fill, border, mark) = pill_colors(p, &state, ctrl.hovered, ctrl.move_mode);
        let (cx, cy) = (slot.0 + slot.2 / 2.0, slot.1 + slot.3 / 2.0);
        let resized = (w, h) != self.last_size;
        self.last_size = (w, h);

        CATransaction::begin();
        CATransaction::setDisableActions(!resized);
        CATransaction::setAnimationDuration(0.24);
        self.capsule.setFrame(rect(cx - w / 2.0, cy - h / 2.0, w, h));
        self.capsule.setCornerRadius(h / 2.0);
        self.capsule.setBackgroundColor(Some(&cg(fill)));
        self.capsule.setBorderColor(Some(&cg(border)));
        CATransaction::commit();

        CATransaction::begin();
        CATransaction::setDisableActions(true);
        if ctrl.move_mode {
            let (scale, blur) = move_glow(now);
            self.capsule.setShadowColor(Some(&cg(Gray { level: p.glow.level, alpha: 1.0 })));
            self.capsule.setShadowOpacity((p.glow.alpha * scale).min(1.0) as f32);
            self.capsule.setShadowRadius(blur / 2.0);
        } else {
            self.capsule.setShadowOpacity(0.0);
        }
        self.dash.setHidden(!ctrl.dash() || ctrl.move_mode);
        self.dash.setFrame(rect(cx - 6.0, cy - 1.0, 12.0, 2.0));
        self.dash.setBackgroundColor(Some(&cg(mark)));
        self.render_label(ctrl, mark, cx, cy);
        self.render_bars(ctrl, mark, cx, cy, now);
        self.render_dots(&state, ctrl.move_mode, mark, cx, cy, now);
        CATransaction::commit();
    }

    fn render_label(&mut self, ctrl: &Controller, mark: Gray, cx: f64, cy: f64) {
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
        self.label.setFrame(rect(cx - 44.0, cy - 7.5, 88.0, 15.0));
    }

    fn render_bars(&mut self, ctrl: &mut Controller, mark: Gray, cx: f64, cy: f64, now: f64) {
        let show = ctrl.bar_count() == 7;
        let reactive = ctrl.reactive() || ctrl.visual_state() == "speaking";
        let frame = if show { Some(ctrl.bars.step(now, reactive)) } else { None };
        let total = 7.0 * BAR_W + 6.0 * BAR_GAP;
        for (i, bar) in self.bars.iter().enumerate() {
            bar.setHidden(!show);
            let Some(f) = frame else { continue };
            let bh = f.heights[i];
            bar.setFrame(rect(cx - total / 2.0 + i as f64 * (BAR_W + BAR_GAP), cy - bh / 2.0, BAR_W, bh));
            bar.setBackgroundColor(Some(&cg(mark)));
            bar.setOpacity(f.opacity as f32);
        }
    }

    fn render_dots(&mut self, state: &str, move_mode: bool, mark: Gray, cx: f64, cy: f64, now: f64) {
        let show = state == "thinking" && !move_mode;
        let total = 3.0 * DOT + 2.0 * DOT_GAP;
        for (i, dot) in self.dots.iter().enumerate() {
            dot.setHidden(!show);
            if !show { continue; }
            let (scale, opacity) = dot_pulse(i, now);
            let d = DOT * scale;
            let x = cx - total / 2.0 + i as f64 * (DOT + DOT_GAP) + DOT / 2.0;
            dot.setFrame(rect(x - d / 2.0, cy - d / 2.0, d, d));
            dot.setCornerRadius(d / 2.0);
            dot.setBackgroundColor(Some(&cg(mark)));
            dot.setOpacity(opacity as f32);
        }
    }
}
