//! The footer's Core Animation layers: a top hairline, up to three text cells and two
//! dividers, all children of the card layer. Colors come only from the pill palette.
//! Nothing animates and nothing is scheduled: the layers change only when the card redraws.

use super::layout::{char_budget, cut, label_with_counter, select_layout, type_layout, Cell, BODY_FONT_PT, CHEVRON_W, FOOTER_H, HAIRLINE};
use super::mode::FooterState;
use crate::native::palette::Palette;
use crate::native::pill_layers::{cg, named, rect, set_font, set_text, text_layer};
use objc2::rc::Retained;
use objc2_app_kit::NSFont;
use objc2_quartz_core::{kCAAlignmentCenter, CALayer, CATextLayer};
use serde_json::{json, Value};

/// Height of one body line, so the text sits in the middle of the 31 pt strip.
const LINE_H: f64 = 15.0;

pub struct FooterLayers {
    top: Retained<CALayer>,
    dividers: [Retained<CALayer>; 2],
    texts: [Retained<CATextLayer>; 3],
    /// What was last drawn, as text per shown cell, for the probe report.
    shown: Vec<String>,
    /// Input cell in card coordinates, while the type input is open.
    pub input: Option<(f64, f64, f64, f64)>,
}

impl FooterLayers {
    pub fn new(card: &CALayer, scale: f64) -> FooterLayers {
        let top = CALayer::new();
        named(&top, "footer-top");
        card.addSublayer(&top);
        let dividers = [(); 2].map(|_| { let d = CALayer::new(); named(&d, "footer-divider"); card.addSublayer(&d); d });
        let font = NSFont::systemFontOfSize_weight(BODY_FONT_PT, 0.0);
        let texts = [(); 3].map(|_| {
            let t = text_layer(card, &font, scale);
            t.setWrapped(false);
            t.setAlignmentMode(unsafe { kCAAlignmentCenter });
            named(&t, "footer-text");
            t
        });
        let layers = FooterLayers { top, dividers, texts, shown: Vec::new(), input: None };
        layers.hide();
        layers
    }

    pub fn set_scale(&self, scale: f64) {
        self.top.setContentsScale(scale);
        for t in &self.texts { t.setContentsScale(scale); }
    }

    pub fn hide(&self) {
        self.top.setHidden(true);
        for d in &self.dividers { d.setHidden(true); }
        for t in &self.texts { t.setHidden(true); }
    }

    /// Draws the footer at `y` (the card's footer top) across `width`. No options hides it all.
    pub fn render(&mut self, state: &FooterState, p: &Palette, y: f64, width: f64) {
        self.shown.clear();
        self.input = None;
        if state.count() == 0 { return self.hide(); }
        let layout = if state.is_typing() { type_layout(width) } else { select_layout(state.count(), width) };
        self.top.setHidden(false);
        self.top.setFrame(rect(0.0, y, width, HAIRLINE));
        self.top.setBackgroundColor(Some(&cg(p.border)));
        for (i, d) in self.dividers.iter().enumerate() {
            let at = layout.dividers.get(i).copied();
            d.setHidden(at.is_none());
            if let Some(x) = at {
                d.setFrame(rect(x, y + HAIRLINE, HAIRLINE, FOOTER_H - HAIRLINE));
                d.setBackgroundColor(Some(&cg(p.border)));
            }
        }
        for (i, t) in self.texts.iter().enumerate() {
            let Some(placed) = layout.cells.get(i) else { t.setHidden(true); continue };
            let (text, ink) = cell_text(state, placed.cell, placed.w);
            if placed.cell == Cell::Input { self.input = Some((placed.x, y + HAIRLINE, placed.w, FOOTER_H - HAIRLINE)); }
            t.setHidden(text.is_empty());
            set_font(t, &NSFont::systemFontOfSize_weight(if matches!(placed.cell, Cell::Prev | Cell::Next | Cell::Back) { BODY_FONT_PT + 3.0 } else { BODY_FONT_PT }, 0.0));
            set_text(t, &text);
            t.setForegroundColor(Some(&cg(if ink { p.ink } else { p.muted })));
            let lift = if matches!(placed.cell, Cell::Prev | Cell::Next | Cell::Back) { -1.0 } else { 0.0 };
            t.setFrame(rect(placed.x + 4.0, y + HAIRLINE + (FOOTER_H - HAIRLINE - LINE_H) / 2.0 + lift, (placed.w - 8.0).max(1.0), LINE_H + 3.0));
            self.shown.push(text);
        }
    }

    /// What a probe reads: the texts on the cells and where the footer sits.
    pub fn report(&self, state: &FooterState, y: f64) -> Value {
        json!({ "options": state.count(), "index": state.index, "typing": state.is_typing(), "height": state.height(),
            "top": y, "texts": self.shown, "chevron_w": CHEVRON_W, "input": self.input })
    }
}

/// The words on a cell and whether they are in full ink (otherwise muted).
fn cell_text(state: &FooterState, cell: Cell, width: f64) -> (String, bool) {
    let budget = char_budget(width);
    match cell {
        Cell::Prev | Cell::Back => ("\u{2039}".into(), false),
        Cell::Next => ("\u{203A}".into(), false),
        Cell::Apply => ("Apply \u{21B5}".into(), true),
        Cell::Input => (String::new(), true),
        Cell::Label => (state.current().map_or(String::new(), |c| label_with_counter(&c.label, state.index, state.count(), budget)), true),
        Cell::Option(i) => (state.options().get(i).map_or(String::new(), |c| cut(&c.label, budget)), true),
    }
}
