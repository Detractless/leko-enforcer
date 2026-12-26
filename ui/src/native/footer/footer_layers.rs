//! The T3-style monochrome composer footer: optional quick-reply chips, rounded `#161616`
//! composer card, live dictation waveform, outline mic button, and circular `↑` send button.

use super::app_discovery;
use super::layout::{composer_layout_top, cut, BODY_FONT_PT, BTN_SIZE};
use super::mode::FooterState;
use crate::native::palette::{Gray, Palette};
use crate::native::pill_layers::{as_path, cg, named, rect, set_text, shape, text_layer};
use objc2::rc::Retained;
use objc2_app_kit::NSFont;
use objc2_core_foundation::{CFRetained, CGAffineTransform, CGPoint};
use crate::native::thread::column_parts::part_backing::{backing, Part, BAR_RADIUS};
use objc2_core_graphics::CGMutablePath;
use objc2_quartz_core::{kCAAlignmentCenter, kCALineCapRound, kCALineJoinRound, CALayer, CAShapeLayer, CATextLayer};
use serde_json::{json, Value};

/// The icon paths are drawn on a 32 point grid: centre that grid on the button and scale it to fit.
fn fit_icon(icon: &CAShapeLayer) {
    let s = BTN_SIZE / 32.0;
    icon.setBounds(rect(0.0, 0.0, 32.0, 32.0));
    icon.setPosition(CGPoint { x: BTN_SIZE / 2.0, y: BTN_SIZE / 2.0 });
    icon.setAffineTransform(CGAffineTransform { a: s, b: 0.0, c: 0.0, d: s, tx: 0.0, ty: 0.0 });
}

/// The mic button's disc and line colors. At rest it has no disc and a quiet line; while it
/// listens it is the same solid ink disc as the armed send button, with no ring.
pub(super) fn mic_look(dictating: bool, p: &Palette) -> (Gray, Gray) {
    if dictating { (p.ink, p.fill) } else { (Gray { level: 0.0, alpha: 0.0 }, p.muted) }
}

fn build_mic_path() -> CFRetained<CGMutablePath> {
    let p = CGMutablePath::new();
    let r = super::super::pill_layers::rounded_path(13.0, 6.0, 6.0, 11.5, [3.0; 4]);
    unsafe {
        CGMutablePath::add_path(Some(&p), std::ptr::null(), Some(&r));
        CGMutablePath::move_to_point(Some(&p), std::ptr::null(), 9.5, 14.0);
        CGMutablePath::add_arc(Some(&p), std::ptr::null(), 16.0, 14.0, 6.5, std::f64::consts::PI, 0.0, true);
        CGMutablePath::move_to_point(Some(&p), std::ptr::null(), 16.0, 20.5);
        CGMutablePath::add_line_to_point(Some(&p), std::ptr::null(), 16.0, 24.5);
        CGMutablePath::move_to_point(Some(&p), std::ptr::null(), 12.5, 24.5);
        CGMutablePath::add_line_to_point(Some(&p), std::ptr::null(), 19.5, 24.5);
    }
    p
}

fn build_arrow_path() -> CFRetained<CGMutablePath> {
    let p = CGMutablePath::new();
    unsafe {
        CGMutablePath::move_to_point(Some(&p), std::ptr::null(), 11.0, 15.0);
        CGMutablePath::add_line_to_point(Some(&p), std::ptr::null(), 16.0, 10.0);
        CGMutablePath::add_line_to_point(Some(&p), std::ptr::null(), 21.0, 15.0);
        CGMutablePath::move_to_point(Some(&p), std::ptr::null(), 16.0, 22.0);
        CGMutablePath::add_line_to_point(Some(&p), std::ptr::null(), 16.0, 10.0);
    }
    p
}

pub struct FooterLayers {
    chip_bgs: [Retained<CALayer>; 4],
    chip_texts: [Retained<CATextLayer>; 4],
    composer_box: Retained<CALayer>,
    mic_bg: Retained<CALayer>,
    mic_icon: Retained<CAShapeLayer>,
    send_bg: Retained<CALayer>,
    send_icon: Retained<CAShapeLayer>,
    wave_bars: [Retained<CALayer>; 5],
    shown: Vec<String>,
    /// Per shown chip: its fill and text levels (0-255), for the probe.
    looks: Vec<(u8, u8)>,
    /// Input cell in card coordinates while the card is open.
    pub input: Option<(f64, f64, f64, f64)>,
}

impl FooterLayers {
    pub fn new(card: &CALayer, scale: f64) -> FooterLayers {
        let font = NSFont::systemFontOfSize_weight(BODY_FONT_PT, 0.0);
        let chip_bgs = [(); 4].map(|_| {
            let l = CALayer::new();
            l.setCornerRadius(12.0);
            l.setBorderWidth(1.0);
            named(&l, "footer-chip");
            card.addSublayer(&l);
            l
        });
        let chip_texts = [(); 4].map(|_| {
            let t = text_layer(card, &font, scale);
            t.setWrapped(false);
            t.setAlignmentMode(unsafe { kCAAlignmentCenter });
            named(&t, "footer-chip-text");
            t
        });
        let composer_box = CALayer::new();
        composer_box.setCornerRadius(BAR_RADIUS);
        composer_box.setBorderWidth(1.0);
        named(&composer_box, "composer-box");
        card.addSublayer(&composer_box);

        let mic_bg = CALayer::new();
        mic_bg.setCornerRadius(BTN_SIZE / 2.0);
        mic_bg.setBorderWidth(1.0);
        named(&mic_bg, "composer-mic");
        card.addSublayer(&mic_bg);

        let mic_icon = shape(&mic_bg);
        mic_icon.setLineWidth(1.65);
        mic_icon.setLineCap(unsafe { kCALineCapRound });
        mic_icon.setLineJoin(unsafe { kCALineJoinRound });
        mic_icon.setFillColor(None);
        mic_icon.setPath(Some(&as_path(&build_mic_path())));

        let send_bg = CALayer::new();
        send_bg.setCornerRadius(BTN_SIZE / 2.0);
        named(&send_bg, "composer-send");
        card.addSublayer(&send_bg);

        let send_icon = shape(&send_bg);
        send_icon.setLineWidth(1.9);
        send_icon.setLineCap(unsafe { kCALineCapRound });
        send_icon.setLineJoin(unsafe { kCALineJoinRound });
        send_icon.setFillColor(None);
        send_icon.setPath(Some(&as_path(&build_arrow_path())));

        let wave_bars = [(); 5].map(|_| {
            let b = CALayer::new();
            b.setCornerRadius(1.25);
            card.addSublayer(&b);
            b
        });

        let layers = FooterLayers { chip_bgs, chip_texts, composer_box, mic_bg, mic_icon, send_bg, send_icon, wave_bars, shown: Vec::new(), looks: Vec::new(), input: None };
        layers.hide();
        layers
    }

    pub fn set_scale(&self, scale: f64) {
        self.composer_box.setContentsScale(scale);
        self.mic_icon.setContentsScale(scale);
        self.send_icon.setContentsScale(scale);
        for t in &self.chip_texts { t.setContentsScale(scale); }
    }

    pub fn hide(&self) {
        for b in &self.chip_bgs { b.setHidden(true); }
        for t in &self.chip_texts { t.setHidden(true); }
        self.composer_box.setHidden(true);
        self.mic_bg.setHidden(true);
        self.send_bg.setHidden(true);
        for b in &self.wave_bars { b.setHidden(true); }
    }

    /// Draws the quick-reply chips and always-on composer at `y` across `width`.
    pub fn render(&mut self, state: &FooterState, p: &Palette, y: f64, width: f64, has_text: bool, now: f64) {
        self.shown.clear();
        self.looks.clear();
        let labels: Vec<&str> = state.options().iter().map(|o| o.label.as_str()).collect();
        let lay = composer_layout_top(width, &labels, state.grow, state.index, state.top);
        // Chevron mode draws the chip, then the two arrows, in the first three slots.
        let mut cells: Vec<(String, (f64, f64, f64, f64), bool)> = lay.chips.iter()
            .map(|&(k, r)| (if lay.arrows.is_some() { app_discovery::chip_text(&labels, k, width) } else { cut(&labels[k], 22) }, r, state.options()[k].primary)).collect();
        if let Some((p, n)) = lay.arrows { cells.push(("\u{2039}".into(), p, false)); cells.push(("\u{203a}".into(), n, false)); }
        for i in 0..4 {
            let Some((text, r, primary)) = cells.get(i).cloned() else {
                self.chip_bgs[i].setHidden(true);
                self.chip_texts[i].setHidden(true);
                continue;
            };
            self.chip_bgs[i].setHidden(false);
            self.chip_bgs[i].setFrame(rect(r.0, y + r.1, r.2, r.3));
            // A primary option is a filled ink chip with fill-colored text.
            self.chip_bgs[i].setBackgroundColor(Some(&cg(if primary { p.ink } else { backing(Part::Chip, p) })));
            self.chip_bgs[i].setBorderColor(Some(&cg(if primary { p.ink } else { p.close_border })));
            self.chip_texts[i].setHidden(false);
            set_text(&self.chip_texts[i], &text);
            self.chip_texts[i].setForegroundColor(Some(&cg(if primary { p.fill } else { p.ink })));
            self.chip_texts[i].setFrame(rect(r.0 + 6.0, y + r.1 + 4.5, (r.2 - 12.0).max(1.0), 15.0));
            self.shown.push(text);
            let (fill, ink) = if primary { (p.ink, p.fill) } else { (backing(Part::Chip, p), p.ink) };
            self.looks.push(((fill.level * 255.0).round() as u8, (ink.level * 255.0).round() as u8));
        }

        let box_fill = backing(Part::MessageBar, p);
        let box_border = if state.dictating { p.listen_border } else { p.speak_border };
        self.composer_box.setHidden(false);
        self.composer_box.setFrame(rect(lay.box_rect.0, y + lay.box_rect.1, lay.box_rect.2, lay.box_rect.3));
        self.composer_box.setBackgroundColor(Some(&cg(box_fill)));
        self.composer_box.setBorderColor(Some(&cg(box_border)));

        // The settings look has no typing line: no box to type in, no microphone, no send button.
        if state.settings {
            self.input = None;
            for l in [&self.mic_bg, &self.send_bg].into_iter().chain(&self.wave_bars) { l.setHidden(true); }
            return;
        }

        // While dictating, the waves sit at the start of the text line and the field moves past them.
        let field = lay.field_rect(state.dictating);
        self.input = Some((field.0, y + field.1, field.2, field.3));

        self.mic_bg.setHidden(false);
        self.mic_bg.setFrame(rect(lay.mic_rect.0, y + lay.mic_rect.1, lay.mic_rect.2, lay.mic_rect.3));
        // Listening looks like the armed send button: a solid ink disc, the mic in the bar's color.
        let (mic_fill, mic_ink) = mic_look(state.dictating, p);
        self.mic_bg.setBackgroundColor(Some(&cg(mic_fill)));
        self.mic_bg.setBorderColor(Some(&cg(Gray { level: 0.0, alpha: 0.0 })));
        fit_icon(&self.mic_icon);
        self.mic_icon.setStrokeColor(Some(&cg(mic_ink)));

        self.send_bg.setHidden(false);
        self.send_bg.setFrame(rect(lay.send_rect.0, y + lay.send_rect.1, lay.send_rect.2, lay.send_rect.3));
        self.send_bg.setBackgroundColor(Some(&cg(if has_text { p.ink } else { p.user_bubble })));
        fit_icon(&self.send_icon);
        self.send_icon.setStrokeColor(Some(&cg(if has_text { p.fill } else { p.muted })));

        for (i, bar) in self.wave_bars.iter().enumerate() {
            bar.setHidden(!state.dictating);
            if state.dictating {
                let phase = (now * 0.008 + i as f64 * 0.9).sin() * 0.5 + 0.5;
                let h = 4.0 + phase * 11.0;
                let bx = lay.wave_rect.0 + i as f64 * 5.0;
                let by = y + lay.wave_rect.1 + (16.0 - h) / 2.0;
                bar.setFrame(rect(bx, by, 2.5, h));
                bar.setBackgroundColor(Some(&cg(p.ink)));
            }
        }
    }

    /// Moves the bar's backing to a page's own left edge and width (Browse and one model's page
    /// are wider than the typing bar), keeping its top and height.
    pub fn span_box(&self, x: f64, width: f64) {
        let f = self.composer_box.frame();
        self.composer_box.setFrame(rect(x, f.origin.y, width, f.size.height));
    }

    pub fn report(&self, state: &FooterState, y: f64) -> Value {
        json!({ "options": state.count(), "dictating": state.dictating, "height": state.height(),
            "top": y, "texts": self.shown, "chip_looks": self.looks, "input": self.input })
    }
}

#[cfg(test)]
mod tests {
    use super::mic_look;
    use crate::native::palette::palette;

    #[test]
    fn a_listening_mic_is_a_solid_ink_disc_like_the_armed_send_button() {
        for theme in ["dark", "light"] {
            let p = palette(theme);
            let (disc, line) = mic_look(true, p);
            assert_eq!((disc, line), (p.ink, p.fill), "{theme}: ink disc, mic in the bar's color");
            assert_ne!(disc, p.user_bubble, "{theme}: the gray disc is gone");
            let (rest_disc, rest_line) = mic_look(false, p);
            assert_eq!((rest_disc.alpha, rest_line), (0.0, p.muted), "{theme}: no disc at rest");
        }
    }
}
