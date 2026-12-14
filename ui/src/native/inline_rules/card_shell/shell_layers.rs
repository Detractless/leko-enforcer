//! Core Animation layers of the unified card. A `Scene` of pieces becomes shape and text layers
//! in the thread's layer list, so one rebuild frees them. The inner list lives in a clipped
//! container with its own layer that a wheel slides without a rebuild. Layers only: no shadow, and
//! every color is a gray from the palette.

use super::card_icons::placed;
use super::inner_scroll::ListSpec;
use super::shell_layout::{paint, Paint, Piece, Scene, R};
use crate::native::inline_rules::{Hit, RuleViews};
use crate::native::palette::{Gray, Palette};
use crate::native::pill_layers::{as_path, cg, lines, measure, named, rect, rounded_path, set_text, shape, text_layer};
use crate::native::thread::bubble_layers::PAD_LEFT;
use crate::native::Rect;
use objc2::rc::Retained;
use objc2::Message;
use objc2_app_kit::NSFont;
use objc2_quartz_core::{kCAAlignmentRight, kCALineCapRound, kCATruncationEnd, CALayer};
use serde_json::{json, Value};

/// A gray as `[level 0-255, alpha]`, for a probe.
pub fn g255(g: Gray) -> Value { json!([(g.level * 255.0).round() as u32, g.alpha]) }

/// The real text metric: Core Text size of `text` at `pt` within `max_w`.
pub fn measure_pt(text: &str, pt: f64, max_w: f64) -> (f64, f64) { measure(text, &NSFont::systemFontOfSize_weight(pt, 0.0), max_w) }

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
}

fn fill_of(p: &Palette, which: Paint) -> Option<objc2_core_foundation::CFRetained<objc2_core_graphics::CGColor>> {
    (which != Paint::Clear).then(|| cg(paint(p, which)))
}

/// Draws `piece` into `parent`, moved by `(ox, oy)`.
fn draw_piece(parent: &CALayer, keep: &mut Vec<Retained<CALayer>>, piece: &Piece, p: &Palette, (ox, oy): (f64, f64), scale: f64, facts: &mut Vec<(Rect, Value)>) {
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
            layer.setForegroundColor(Some(&cg(paint(p, *which))));
            layer.setOpacity(*opacity);
            layer.setFrame(rect(r.0 + ox, r.1 + oy, r.2, r.3));
            named(&layer, "text");
            keep.push((&*layer as &CALayer).retain());
            facts.push(((r.0 + ox, r.1 + oy, r.2, r.3), json!({ "kind": "text", "text": text, "pt": pt, "ink": g255(paint(p, *which)), "opacity": opacity, "wrap": wrap })));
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
        Piece::Icon { kind, r, paint: which, opacity } => {
            let layer = shape(parent);
            let runs = placed(*kind, (r.0 + ox, r.1 + oy, r.2, r.3));
            let refs: Vec<&[(f64, f64)]> = runs.iter().map(|run| run.as_slice()).collect();
            layer.setLineCap(unsafe { kCALineCapRound });
            layer.setLineWidth(1.3);
            layer.setFillColor(None);
            layer.setStrokeColor(Some(&cg(paint(p, *which))));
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
        self.draw_scene(parent, keep, &scene, p, (PAD_LEFT, top), views.list_offset, scale)
    }

    fn draw_scene(&mut self, parent: &CALayer, keep: &mut Vec<Retained<CALayer>>, scene: &Scene, p: &Palette, (ox, oy): (f64, f64), offset: f64, scale: f64) -> f64 {
        for piece in &scene.pieces { draw_piece(parent, keep, piece, p, (ox, oy), scale, &mut self.facts); }
        self.hits = scene.hits.iter().map(|(r, h)| ((r.0 + ox, r.1 + oy, r.2, r.3), *h)).collect();
        self.prompt = (scene.prompt.0 + ox, scene.prompt.1 + oy, scene.prompt.2, scene.prompt.3);
        self.origin = (ox, oy);
        if let Some(list) = &scene.list {
            let view = (list.view.0 + ox, list.view.1 + oy, list.view.2, list.view.3);
            self.offset = list.clamp(offset);
            let clip = CALayer::new();
            clip.setMasksToBounds(true);
            clip.setFrame(rect(view.0, view.1, view.2, view.3));
            named(&clip, "list-clip");
            parent.addSublayer(&clip);
            keep.push(clip.retain());
            let inner = CALayer::new();
            inner.setFrame(rect(0.0, -self.offset, view.2, list.content_h.max(view.3)));
            named(&inner, "list-inner");
            clip.addSublayer(&inner);
            let mut inner_facts = Vec::new();
            for piece in &list.pieces { draw_piece(&inner, keep, piece, p, (0.0, 0.0), scale, &mut inner_facts); }
            self.facts.extend(inner_facts.into_iter().map(|(r, f)| ((r.0 + view.0, r.1 + view.1, r.2, r.3), f)));
            self.facts.push((view, json!({ "kind": "list", "content_h": list.content_h, "max_offset": list.max_offset() })));
            self.inner = Some(inner);
            self.list = Some((view, list.clone()));
        }
        self.bottom = oy + scene.h;
        self.bottom
    }

    /// A wheel of `dy` at a content point. `Some(new offset)` when the list takes it: only the
    /// list's own layer moves, so nothing rebuilds. None leaves the wheel to the thread.
    pub fn wheel(&mut self, x: f64, y: f64, dy: f64) -> Option<f64> {
        let (_, list) = self.list.as_ref()?;
        let next = list.wheel(self.offset, x - self.origin.0, y - self.origin.1, dy)?;
        self.offset = next;
        if let Some(inner) = &self.inner {
            let f = inner.frame();
            inner.setFrame(rect(f.origin.x, -next, f.size.width, f.size.height));
        }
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
