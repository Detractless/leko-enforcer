//! Core Animation layers of the unified card. A `Scene` of pieces becomes shape and text layers
//! in the thread's layer list, so one rebuild frees them. The inner list lives in a clipped
//! container with its own layer that a wheel slides without a rebuild. Layers only: no shadow, and
//! every color is a gray from the palette.

use super::card_icons::placed;
use super::inner_scroll::{clipped, ListSpec};
use super::shell_layout::{paint, slice_points, Paint, Piece, Scene, Zone, CARD_W, R, SMALL_PT};
use crate::native::inline_rules::{Hit, RuleViews};
use crate::native::palette::{Gray, Palette};
use crate::native::pill_layers::{as_path, cg, lines, measure, named, rect, rounded_path, set_text, shape, text_layer};
use crate::native::term_hints::{term_spans::Span, underlines};
use crate::native::Rect;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{AnyThread, Message};
use objc2_app_kit::{NSColor, NSFont, NSFontAttributeName, NSForegroundColorAttributeName};
use objc2_core_foundation::{CFAttributedString, CFRange, CGSize};
use objc2_core_text::CTFramesetter;
use objc2_foundation::{NSAttributedString, NSDictionary, NSMutableAttributedString, NSString};
use objc2_quartz_core::{kCAAlignmentRight, kCALineCapRound, kCATruncationEnd, CALayer, CAShapeLayer, CATextLayer, CATransaction};
use serde_json::{json, Value};

/// How faint the other marked pieces go while one is hovered.
const DIM: f32 = 0.35;
/// The gap between two ring slices.
const SLICE_GAP: f64 = 2.0;

/// The tip that follows the pointer: its box, the name and the lines under it.
type Tip = (Retained<CAShapeLayer>, Retained<CATextLayer>, Retained<CATextLayer>);

fn tip_fonts() -> (Retained<NSFont>, Retained<NSFont>) { (NSFont::systemFontOfSize_weight(SMALL_PT, 0.3), NSFont::systemFontOfSize_weight(SMALL_PT, 0.0)) }

/// The hidden tip layers: the ink as the box and the card's fill as the words, so it stands out.
fn tip_layers(parent: &CALayer, keep: &mut Vec<Retained<CALayer>>, p: &Palette, scale: f64) -> Tip {
    let bg = shape(parent);
    bg.setFillColor(Some(&cg(p.ink)));
    bg.setStrokeColor(None);
    let (bold, plain) = tip_fonts();
    let (name, more) = (text_layer(parent, &bold, scale), text_layer(parent, &plain, scale));
    let all: [&CALayer; 3] = [&bg, &name, &more];
    for layer in all {
        layer.setOpacity(0.0);
        named(layer, "hover-tip");
        keep.push(layer.retain());
    }
    name.setForegroundColor(Some(&cg(p.fill)));
    more.setForegroundColor(Some(&cg(Gray { level: p.fill.level, alpha: 0.72 })));
    (bg, name, more)
}

/// A gray as `[level 0-255, alpha]`, for a probe.
pub fn g255(g: Gray) -> Value { json!([(g.level * 255.0).round() as u32, g.alpha]) }

/// The real text metric: Core Text size of `text` at `pt` within `max_w`.
pub fn measure_pt(text: &str, pt: f64, max_w: f64) -> (f64, f64) { measure(text, &NSFont::systemFontOfSize_weight(pt, 0.0), max_w) }

/// The size of a string that carries its own fonts, from the same engine as `measure`.
pub fn measure_rich(text: &NSAttributedString, max_w: f64) -> (f64, f64) {
    if text.length() == 0 { return (0.0, 0.0); }
    let cf: &CFAttributedString = unsafe { &*(text as *const NSAttributedString as *const CFAttributedString) };
    let setter = unsafe { CTFramesetter::with_attributed_string(cf) };
    let size = unsafe { setter.suggest_frame_size_with_constraints(CFRange { location: 0, length: 0 }, None, CGSize::new(max_w, 1.0e6), std::ptr::null_mut()) };
    (size.width.ceil() + 1.0, size.height.ceil() + 1.0)
}

/// One line made of runs, each `(text, weight)`, in one size and one gray, so a part of a
/// sentence can be bold. The gray is set on the string itself: a text layer shows such a string
/// with its own colors and ignores the layer's.
pub fn rich(runs: &[(&str, f64)], pt: f64, ink: Gray) -> Retained<NSMutableAttributedString> {
    let out = NSMutableAttributedString::new();
    let color = NSColor::colorWithSRGBRed_green_blue_alpha(ink.level, ink.level, ink.level, ink.alpha);
    for (text, weight) in runs.iter().filter(|(text, _)| !text.is_empty()) {
        let font = NSFont::systemFontOfSize_weight(pt, *weight);
        let keys: [&NSString; 2] = unsafe { [NSFontAttributeName, NSForegroundColorAttributeName] };
        let values: [&AnyObject; 2] = [&font, &color];
        let attrs = NSDictionary::from_slices(&keys, &values);
        let run = unsafe { NSAttributedString::initWithString_attributes(NSAttributedString::alloc(), &NSString::from_str(text), Some(&attrs)) };
        out.appendAttributedString(&run);
    }
    out
}

pub fn set_rich(layer: &CATextLayer, text: &NSAttributedString) {
    let value: &AnyObject = text;
    unsafe { layer.setString(Some(value)) };
}

/// Hit rects (content coordinates), the inner list and the facts a probe reports.
#[derive(Default)]
pub struct InlineLayers {
    pub hits: Vec<(Rect, Hit)>,
    /// The list's clipped viewport (content coordinates) and its spec, when the card has one.
    pub list: Option<(Rect, ListSpec)>,
    inner: Option<Retained<CALayer>>,
    /// The list's current scroll offset.
    pub offset: f64,
    /// One entry per drawn piece: its content rect and what a probe may check.
    pub facts: Vec<(Rect, Value)>,
    pub bottom: f64,
    /// The prompt's text rect in content coordinates.
    pub prompt: Rect,
    /// Where the card's top-left sits in content coordinates.
    origin: (f64, f64),
    /// The card's hover zones (card coordinates), the layers they light or dim as
    /// `(layer, key, glow)`, the tip and the key under the pointer.
    zones: Vec<Zone>,
    marks: Vec<(Retained<CALayer>, usize, bool)>,
    tip: Option<Tip>,
    hot: Option<usize>,
}

fn fill_of(p: &Palette, which: Paint) -> Option<objc2_core_foundation::CFRetained<objc2_core_graphics::CGColor>> {
    match which {
        Paint::Clear => None,
        Paint::Danger => Some(crate::native::settings_pages::page_layers::exit_red(p)),
        _ => Some(cg(paint(p, which))),
    }
}

/// Draws `piece` into `parent`, moved by `(ox, oy)`.
pub(super) fn draw_piece(parent: &CALayer, keep: &mut Vec<Retained<CALayer>>, piece: &Piece, p: &Palette, (ox, oy): (f64, f64), scale: f64, facts: &mut Vec<(Rect, Value)>) {
    match piece {
        Piece::Box { r, radii, fill, stroke, opacity, name } => {
            let layer = shape(parent);
            layer.setPath(Some(as_path(&rounded_path(r.0 + ox + 0.5, r.1 + oy + 0.5, r.2 - 1.0, r.3 - 1.0, *radii))));
            layer.setFillColor(fill_of(p, *fill).as_deref());
            layer.setStrokeColor(fill_of(p, *stroke).as_deref());
            layer.setOpacity(*opacity);
            named(&layer, name);
            keep.push((&*layer as &CALayer).retain());
            facts.push(((r.0 + ox, r.1 + oy, r.2, r.3), json!({ "kind": "box", "name": name, "radius": radii[0], "radii": radii, "fill": g255(paint(p, *fill)), "stroke": g255(paint(p, *stroke)), "opacity": opacity })));
        }
        Piece::Line { r, paint: which } => {
            let layer = shape(parent);
            layer.setPath(Some(as_path(&rounded_path(r.0 + ox, r.1 + oy, r.2, r.3, [0.0; 4]))));
            layer.setFillColor(Some(&cg(paint(p, *which))));
            layer.setStrokeColor(None);
            named(&layer, "line");
            keep.push((&*layer as &CALayer).retain());
            facts.push(((r.0 + ox, r.1 + oy, r.2, r.3), json!({ "kind": "line", "fill": g255(paint(p, *which)) })));
        }
        Piece::Text { r, text, pt, paint: which, opacity, right, wrap } => {
            let font = NSFont::systemFontOfSize_weight(*pt, 0.0);
            let layer = text_layer(parent, &font, scale);
            if !*wrap {
                layer.setWrapped(false);
                layer.setTruncationMode(unsafe { kCATruncationEnd });
            }
            if *right { layer.setAlignmentMode(unsafe { kCAAlignmentRight }); }
            set_text(&layer, text);
            layer.setForegroundColor(fill_of(p, *which).as_deref());
            layer.setOpacity(*opacity);
            layer.setFrame(rect(r.0 + ox, r.1 + oy, r.2, r.3));
            named(&layer, "text");
            keep.push((&*layer as &CALayer).retain());
            facts.push(((r.0 + ox, r.1 + oy, r.2, r.3), json!({ "kind": "text", "text": text, "pt": pt, "ink": g255(paint(p, *which)), "opacity": opacity, "wrap": wrap, "right": right })));
        }
        Piece::Mono { r, text, pt, paint: which } => {
            let font = NSFont::monospacedDigitSystemFontOfSize_weight(*pt, 0.0);
            let layer = text_layer(parent, &font, scale);
            layer.setWrapped(false);
            layer.setTruncationMode(unsafe { kCATruncationEnd });
            layer.setAlignmentMode(unsafe { kCAAlignmentRight });
            set_text(&layer, text);
            layer.setForegroundColor(Some(&cg(paint(p, *which))));
            layer.setFrame(rect(r.0 + ox, r.1 + oy, r.2, r.3));
            named(&layer, "mono");
            keep.push((&*layer as &CALayer).retain());
            facts.push(((r.0 + ox, r.1 + oy, r.2, r.3), json!({ "kind": "mono", "text": text, "pt": pt, "ink": g255(paint(p, *which)) })));
        }
        Piece::Strong { r, text, pt, paint: which } => {
            let layer = text_layer(parent, &NSFont::systemFontOfSize_weight(*pt, 0.3), scale);
            layer.setWrapped(false);
            set_text(&layer, text);
            layer.setForegroundColor(Some(&cg(paint(p, *which))));
            layer.setFrame(rect(r.0 + ox, r.1 + oy, r.2 + 2.0, r.3));
            keep.push((&*layer as &CALayer).retain());
            facts.push(((r.0 + ox, r.1 + oy, r.2, r.3), json!({ "kind": "text", "strong": true, "text": text, "pt": pt, "ink": g255(paint(p, *which)) })));
        }
        Piece::Dots { r, text, pt, paint: which } => {
            let (g, frame) = (paint(p, *which), (r.0 + ox, r.1 + oy, r.2, r.3));
            let all = Span { start: 0, end: text.len(), utf16: (0, text.encode_utf16().count()), term: 0 };
            let marks = underlines::pieces(text, &[all], &NSFont::systemFontOfSize_weight(*pt, 0.0), frame, false);
            let layer = underlines::layer(parent, &marks, Gray { level: g.level, alpha: g.alpha * underlines::UNDER_ALPHA }, scale).unwrap_or_else(|| shape(parent));
            named(&layer, "count-underline");
            keep.push((&*layer as &CALayer).retain());
            facts.push((frame, json!({ "kind": "dots", "text": text, "pt": pt, "ink": g255(g) })));
        }
        Piece::Slice { c, radii, turn, paint: which, name } => {
            let layer = shape(parent);
            let outline = slice_points((c.0 + ox, c.1 + oy), *radii, *turn, SLICE_GAP);
            layer.setPath(Some(as_path(&lines(&[&outline]))));
            layer.setFillColor(Some(&cg(paint(p, *which))));
            layer.setStrokeColor(None);
            named(&layer, name);
            keep.push((&*layer as &CALayer).retain());
            let side = 2.0 * radii.1;
            facts.push(((c.0 + ox - radii.1, c.1 + oy - radii.1, side, side), json!({ "kind": "slice", "name": name, "turn": [turn.0, turn.1], "fill": g255(paint(p, *which)) })));
        }
        Piece::Icon { kind, r, paint: which, opacity } => {
            let layer = shape(parent);
            let runs = placed(*kind, (r.0 + ox, r.1 + oy, r.2, r.3));
            let refs: Vec<&[(f64, f64)]> = runs.iter().map(|run| run.as_slice()).collect();
            layer.setLineCap(unsafe { kCALineCapRound });
            layer.setLineWidth(1.3);
            layer.setFillColor(None);
            // The same colour its word beside it gets, so a red action's mark is red too.
            layer.setStrokeColor(fill_of(p, *which).as_deref());
            layer.setPath(Some(as_path(&lines(&refs))));
            layer.setOpacity(*opacity);
            named(&layer, &format!("icon-{kind:?}").to_lowercase());
            keep.push((&*layer as &CALayer).retain());
            facts.push(((r.0 + ox, r.1 + oy, r.2, r.3), json!({ "kind": "icon", "icon": format!("{kind:?}"), "ink": g255(paint(p, *which)), "opacity": opacity })));
        }
    }
}

fn inside(r: R, x: f64, y: f64) -> bool { x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3 }

impl InlineLayers {
    /// Forgets every rect and layer handle; the layers themselves are freed with the thread's.
    pub fn reset(&mut self) { *self = InlineLayers::default(); }

    /// Draws the card for `views` with its top at `top` and returns the new bottom. A card
    /// with no readable payload draws nothing and returns `top`. `prompt_h` is the prompt text's
    /// height; the prompt itself is drawn by the caller in `self.prompt`.
    pub fn draw(&mut self, parent: &CALayer, keep: &mut Vec<Retained<CALayer>>, views: &RuleViews, p: &Palette, top: f64, prompt_h: f64, scale: f64) -> f64 {
        let Some(scene) = views.scene(&measure_pt, prompt_h) else { return top };
        self.draw_scene(parent, keep, &scene, p, (crate::corner_column::SIDE, top), views.list_offset, scale)
    }

    fn draw_scene(&mut self, parent: &CALayer, keep: &mut Vec<Retained<CALayer>>, scene: &Scene, p: &Palette, (ox, oy): (f64, f64), offset: f64, scale: f64) -> f64 {
        let first = keep.len();
        for piece in &scene.pieces { draw_piece(parent, keep, piece, p, (ox, oy), scale, &mut self.facts); }
        // Every piece drew one layer, so a mark finds its layer by the piece's place.
        self.marks = scene.marks.iter().filter_map(|m| Some((keep.get(first + m.piece)?.clone(), m.key, m.glow))).collect();
        self.zones = scene.zones.clone();
        self.hits = scene.hits.iter().map(|(r, h)| ((r.0 + ox, r.1 + oy, r.2, r.3), *h)).collect();
        self.prompt = (scene.prompt.0 + ox, scene.prompt.1 + oy, scene.prompt.2, scene.prompt.3);
        self.origin = (ox, oy);
        if let Some(list) = &scene.list {
            self.offset = list.clamp(offset);
            let (view, inner) = clipped(parent, keep, list, (ox, oy), self.offset, p, scale, &mut self.facts);
            self.facts.push((view, json!({ "kind": "list", "content_h": list.content_h, "max_offset": list.max_offset() })));
            self.inner = Some(inner);
            self.list = Some((view, list.clone()));
        }
        self.bottom = oy + scene.h;
        // The tip is made last, so it lies over every piece of the card.
        if !self.zones.is_empty() { self.tip = Some(tip_layers(parent, keep, p, scale)); }
        self.bottom
    }

    /// The pointer moved to a content point. The zone under it lights its own pieces, dims the
    /// other marked ones and shows its tip by the pointer; no zone puts everything back. Only
    /// opacities and the tip change, so nothing rebuilds.
    pub fn hover(&mut self, x: f64, y: f64) {
        let Some((bg, name, more)) = &self.tip else { return };
        let zone = self.zones.iter().find(|z| z.area.holds(x - self.origin.0, y - self.origin.1));
        let key = zone.map(|z| z.key);
        if key.is_none() && self.hot.is_none() { return; }
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        if key != self.hot {
            // A zone with no marked piece of its own (a day bar) dims nothing.
            let lit = key.filter(|k| self.marks.iter().any(|(_, own, _)| own == k));
            for (layer, own, glow) in &self.marks {
                let mine = lit == Some(*own);
                layer.setOpacity(if *glow { if mine { 1.0 } else { 0.0 } } else if mine || lit.is_none() { 1.0 } else { DIM });
            }
        }
        let all: [&CALayer; 3] = [bg, name, more];
        for layer in all { layer.setOpacity(if zone.is_some() { 1.0 } else { 0.0 }); }
        if let Some(z) = zone {
            let (bold, plain) = tip_fonts();
            let ((nw, nh), (mw, mh)) = (measure(&z.tip[0], &bold, 1.0e4), measure(&z.tip[1], &plain, 1.0e4));
            let (nw, mw) = (nw.ceil() + 2.0, mw.ceil() + 2.0);
            let (w, h) = (nw.max(mw) + 20.0, nh + mh + 14.0);
            let (tx, ty) = (((x + 14.0).min(self.origin.0 + CARD_W - w - 4.0)).max(self.origin.0 + 4.0),(y + 14.0).min(self.bottom - h - 4.0));
            bg.setPath(Some(as_path(&rounded_path(tx, ty, w, h, [8.0; 4]))));
            set_text(name, &z.tip[0]);
            set_text(more, &z.tip[1]);
            name.setFrame(rect(tx + 10.0, ty + 7.0, nw, nh));
            more.setFrame(rect(tx + 10.0, ty + 7.0 + nh, mw, mh));
        }
        CATransaction::commit();
        self.hot = key;
    }

    /// A wheel of `dy` at a content point. `Some(new offset)` when the list takes it: only the
    /// list's own layer moves, so nothing rebuilds. None leaves the wheel to the thread.
    pub fn wheel(&mut self, x: f64, y: f64, dy: f64) -> Option<f64> {
        let (_, list) = self.list.as_ref()?;
        let next = list.wheel(self.offset, x - self.origin.0, y - self.origin.1, dy)?;
        self.offset = next;
        if let Some(inner) = &self.inner { super::inner_scroll::slide(inner, next); }
        Some(next)
    }

    /// The hit under a content point: the list's rows first (they follow the offset), then the rest.
    pub fn hit(&self, x: f64, y: f64) -> Option<Hit> {
        if let Some((view, list)) = &self.list {
            if inside(*view, x, y) { return list.hit(self.offset, x - self.origin.0, y - self.origin.1); }
        }
        self.hits.iter().find(|(r, _)| inside(*r, x, y)).map(|(_, h)| *h)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2_core_foundation::CFRetained;
    use objc2_core_graphics::{kCGColorSpaceSRGB, CGBitmapContextGetData, CGColorSpace, CGContext, CGImageAlphaInfo};

    extern "C-unwind" {
        fn CGBitmapContextCreate(data: *mut std::ffi::c_void, w: usize, h: usize, bpc: usize, bpr: usize, space: Option<&CGColorSpace>, info: u32) -> Option<std::ptr::NonNull<CGContext>>;
    }

    /// The card's bold time: a rich line keeps its own gray on a text layer, its bold run is
    /// wider than plain, and its words come out in order.
    #[test]
    fn a_rich_line_draws_in_its_own_gray_with_a_wider_bold_run() {
        let ink = Gray { level: 0.5, alpha: 1.0 };
        let (plain, bold) = (rich(&[("10 hours", 0.0)], 12.0, ink), rich(&[("10 hours", 0.4)], 12.0, ink));
        assert!(measure_rich(&bold, 1.0e4).0 > measure_rich(&plain, 1.0e4).0, "the bold run is wider");
        assert_eq!(measure_rich(&plain, 1.0e4), measure_pt("10 hours", 12.0, 1.0e4));
        let line = rich(&[("For ", 0.0), ("10 hours", 0.4), ("", 0.0), (" today.", 0.0)], 12.0, ink);
        assert_eq!(line.string().to_string(), "For 10 hours today.");
        let root = CALayer::new();
        root.setFrame(rect(0.0, 0.0, 120.0, 20.0));
        let layer = text_layer(&root, &NSFont::systemFontOfSize_weight(12.0, 0.0), 2.0);
        layer.setFrame(rect(0.0, 0.0, 120.0, 20.0));
        set_rich(&layer, &line);
        let (w, h) = (240, 40);
        let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB })).unwrap();
        let ctx = unsafe { CGBitmapContextCreate(std::ptr::null_mut(), w, h, 8, w * 4, Some(&space), CGImageAlphaInfo::PremultipliedLast.0) }.unwrap();
        let ctx = unsafe { CFRetained::from_raw(ctx) };
        CGContext::scale_ctm(Some(&ctx), 2.0, 2.0);
        root.renderInContext(&ctx);
        let drawn = unsafe { std::slice::from_raw_parts(CGBitmapContextGetData(Some(&ctx)) as *const u8, w * h * 4) };
        let solid: Vec<u8> = drawn.chunks(4).filter(|px| px[3] > 250).map(|px| px[0]).collect();
        assert!(solid.len() > 20, "the words draw: {} solid pixels", solid.len());
        // A layer's own color is white unless set, so a mid gray proves the string's color won.
        assert!(solid.iter().all(|level| (118..=138).contains(level)), "the words are the mid gray: {:?}", &solid[..8]);
    }
}
