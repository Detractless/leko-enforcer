//! Core Animation layers of the inline Rule Form, and the store of what an inline view put on
//! the thread: hit rects, the hover border of each box and the facts a probe reports. Layers
//! go into the bubble thread's own layer list, so one rebuild frees them. No window shadow.

use super::form_layout::{box_rect, label_rect, view_h, BOX_CORNER, CORNER, GRID, TOP_MARGIN, VIEW_W};
use super::rule_colors::{box_fill, box_stroke, label_ink, value_ink, value_opacity};
use super::{Hit, RuleViews, View};
use crate::native::palette::{Gray, Palette};
use crate::native::pill_layers::{as_path, cg, named, rect, rounded_path, set_text, shape, text_layer};
use crate::native::thread::bubble_layers::PAD_LEFT;
use crate::native::Rect;
use objc2::rc::Retained;
use objc2::Message;
use objc2_app_kit::NSFont;
use objc2_quartz_core::{kCATruncationEnd, kCAAlignmentRight, CALayer, CAShapeLayer, CATextLayer};
use serde_json::{json, Value};

const LABEL_PT: f64 = 11.0;
const VALUE_PT: f64 = 12.0;
const BOX_INSET: f64 = 10.0;

/// A gray as `[level 0-255, alpha]`, for a probe.
pub fn g255(g: Gray) -> Value { json!([(g.level * 255.0).round() as u32, g.alpha]) }

/// Hit rects (content coordinates), hover borders and probe facts of the inline view.
#[derive(Default)]
pub struct InlineLayers {
    pub hits: Vec<(Rect, Hit)>,
    pub boxes: Vec<(Hit, Retained<CAShapeLayer>, bool)>,
    pub hot: Option<Hit>,
    /// One entry per drawn piece: its content rect and what a probe may check.
    pub facts: Vec<(Rect, Value)>,
    pub bottom: f64,
}

/// One truncating text line (end ellipsis) in `frame`, kept in `keep`.
pub fn line_text(parent: &CALayer, keep: &mut Vec<Retained<CALayer>>, font: &NSFont, text: &str, frame: Rect, ink: Gray, opacity: f32, right: bool, scale: f64) -> Retained<CATextLayer> {
    let layer = text_layer(parent, font, scale);
    layer.setWrapped(false);
    layer.setTruncationMode(unsafe { kCATruncationEnd });
    if right { layer.setAlignmentMode(unsafe { kCAAlignmentRight }); }
    set_text(&layer, text);
    layer.setForegroundColor(Some(&cg(ink)));
    layer.setOpacity(opacity);
    layer.setFrame(rect(frame.0, frame.1, frame.2, frame.3));
    keep.push((&*layer as &CALayer).retain());
    layer
}

impl InlineLayers {
    /// Forgets every rect and layer handle; the layers themselves are freed with the thread's.
    pub fn reset(&mut self) { *self = InlineLayers::default(); }

    /// Draws the view for `views` with its top at `top` (after the reply bubble) and returns
    /// the new bottom. An empty view draws nothing and returns `top` unchanged.
    pub fn draw(&mut self, parent: &CALayer, keep: &mut Vec<Retained<CALayer>>, views: &RuleViews, p: &Palette, top: f64, scale: f64) -> f64 {
        match &views.view {
            View::Form(_) => self.draw_form(parent, keep, views, p, top + TOP_MARGIN, scale),
            View::Table(_) => self.draw_table(parent, keep, views, p, top + super::table_layout::TOP_MARGIN, scale),
            View::None => top,
        }
    }

    fn draw_form(&mut self, parent: &CALayer, keep: &mut Vec<Retained<CALayer>>, views: &RuleViews, p: &Palette, top: f64, scale: f64) -> f64 {
        let (x0, h) = (PAD_LEFT, view_h());
        let bg = shape(parent);
        bg.setPath(Some(as_path(&rounded_path(x0 + 0.5, top + 0.5, VIEW_W - 1.0, h - 1.0, [CORNER; 4]))));
        bg.setFillColor(Some(&cg(p.bot_bubble)));
        bg.setStrokeColor(Some(&cg(p.bot_border)));
        named(&bg, "rule-form");
        keep.push((&*bg as &CALayer).retain());
        self.facts.push(((x0, top, VIEW_W, h), json!({ "kind": "form", "radius": CORNER, "fill": g255(p.bot_bubble), "stroke": g255(p.bot_border) })));
        let (label_font, value_font) = (NSFont::systemFontOfSize_weight(LABEL_PT, 0.0), NSFont::systemFontOfSize_weight(VALUE_PT, 0.0));
        let active = views.active_key();
        for (slot, key) in GRID.iter().enumerate() {
            let Some(field) = views.field_at(slot) else { continue };
            let is_active = active.as_deref() == Some(*key);
            let at = |r: Rect| (r.0 + x0, r.1 + top, r.2, r.3);
            let (lr, br) = (at(label_rect(slot)), at(box_rect(slot)));
            let ink = label_ink(p, is_active);
            line_text(parent, keep, &label_font, &field.label, lr, ink, 1.0, false, scale);
            let hit = Hit::Field(slot);
            let outline = shape(parent);
            outline.setPath(Some(as_path(&rounded_path(br.0 + 0.5, br.1 + 0.5, br.2 - 1.0, br.3 - 1.0, [BOX_CORNER; 4]))));
            outline.setFillColor(Some(&cg(box_fill(p))));
            outline.setStrokeColor(Some(&cg(box_stroke(p, is_active))));
            named(&outline, &format!("rule-field-{key}"));
            keep.push((&*outline as &CALayer).retain());
            self.boxes.push((hit, outline, is_active));
            let (pending, shown) = (!field.chosen, if field.chosen { field.value.as_str() } else { "Pending" });
            let th = crate::native::pill_layers::measure(shown, &value_font, 1.0e4).1.max(14.0);
            let (vink, vop) = (value_ink(p, pending), value_opacity(pending));
            line_text(parent, keep, &value_font, shown, (br.0 + BOX_INSET, br.1 + (br.3 - th) / 2.0, br.2 - 2.0 * BOX_INSET, th), vink, vop, false, scale);
            self.hits.push((br, hit));
            self.facts.push((br, json!({ "kind": "field", "slot": slot, "field": key, "label": field.label, "label_ink": g255(ink), "text": shown, "pending": pending,
                "text_ink": g255(vink), "opacity": vop, "box_fill": g255(box_fill(p)), "stroke": g255(box_stroke(p, is_active)), "radius": BOX_CORNER, "active": is_active })));
        }
        self.bottom = top + h;
        self.bottom
    }

    /// The hit under a content point.
    pub fn hit(&self, x: f64, y: f64) -> Option<Hit> {
        self.hits.iter().find(|(r, _)| x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3).map(|(_, h)| *h)
    }

    /// The content rect of a hit.
    pub fn rect_of(&self, hit: Hit) -> Option<Rect> { self.hits.iter().find(|(_, h)| *h == hit).map(|(r, _)| *r) }

    /// Lights the box under the pointer (and unlights the last one) without a rebuild.
    pub fn set_hot(&mut self, hot: Option<Hit>, p: &Palette) {
        if self.hot == hot { return; }
        self.hot = hot;
        for (hit, layer, active) in &self.boxes {
            layer.setStrokeColor(Some(&cg(box_stroke(p, *active || Some(*hit) == hot))));
        }
    }
}
