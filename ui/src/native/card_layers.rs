//! Core Animation layers for the reply card, laid out top to bottom like the old HTML
//! card: query bubble with its Show more tab, reply bubble, a table, the close X, fade
//! edges and scrolling. Text is measured with Core Text inside an autorelease pool.

use super::card_flow::CardFlow;
use super::palette::{think_pulse, Gray, Palette};
use super::pill_layers::{as_path, cg, lines, measure, named, rect, rounded_path, set_font, set_text, shape, slide_in, text_layer};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::NSFont;
use objc2_core_foundation::CFRetained;
use objc2_core_graphics::CGMutablePath;
use objc2_foundation::{NSArray, NSNumber};
use objc2_quartz_core::{kCAAlignmentRight, kCALineCapRound, CAGradientLayer, CALayer, CAShapeLayer, CATextLayer, CATransaction};

pub const CARD_W: f64 = 348.0;
/// Gap between the pill slot and the card.
pub const CARD_GAP: f64 = 8.0;
const PAD_TOP: f64 = 28.0;
const PAD_RIGHT: f64 = 38.0;
const PAD_BOTTOM: f64 = 25.0;
const PAD_LEFT: f64 = 16.0;
const CONTENT_W: f64 = CARD_W - PAD_LEFT - PAD_RIGHT;
const BUBBLE_PAD: (f64, f64) = (6.0, 10.0);
/// The old bubble kept 30 px under the query for its Show more tab.
const QUERY_PAD_BOTTOM: f64 = 30.0;
const TAB_H: f64 = 22.0;
/// How far from its resting place a new card starts, on the pill's side.
const ENTER_RISE: f64 = 32.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CardHit { Outside, Card, Close, Query }

pub struct CardLayers {
    card: Retained<CALayer>,
    viewport: Retained<CALayer>,
    fade: Retained<CAGradientLayer>,
    content: Retained<CALayer>,
    close: Retained<CALayer>,
    close_x: Retained<CAShapeLayer>,
    query_bg: Retained<CAShapeLayer>,
    query_text: Retained<CATextLayer>,
    tab_bg: Retained<CAShapeLayer>,
    tab_line: Retained<CAShapeLayer>,
    tab_text: Retained<CATextLayer>,
    tab_chevron: Retained<CAShapeLayer>,
    body_bg: Retained<CAShapeLayer>,
    body_text: Retained<CATextLayer>,
    table: Vec<Retained<CALayer>>,
    built: Option<(u64, *const Palette)>,
    fade_key: Option<(bool, bool, i64)>,
    last_body: String,
    tab_rect: Option<(f64, f64, f64, f64)>,
    pub card_h: f64,
    pub content_h: f64,
    pub scroll: f64,
    pub card_x: f64,
    pub card_y: f64,
    scale: f64,
}

impl CardLayers {
    pub fn new(root: &CALayer) -> CardLayers {
        let card = CALayer::new();
        card.setCornerRadius(14.0);
        card.setBorderWidth(1.0);
        card.setMasksToBounds(true);
        card.setHidden(true);
        named(&card, "card");
        // Under the pill, so a card sliding in never covers it.
        root.insertSublayer_atIndex(&card, 0);
        let viewport = CALayer::new();
        let fade = CAGradientLayer::new();
        unsafe { viewport.setMask(Some(&fade)) };
        card.addSublayer(&viewport);
        let content = CALayer::new();
        viewport.addSublayer(&content);
        let close = CALayer::new();
        close.setCornerRadius(11.0);
        close.setBorderWidth(1.0);
        card.addSublayer(&close);
        let close_x = shape(&close);
        close_x.setLineWidth(1.5);
        close_x.setLineCap(unsafe { kCALineCapRound });
        close_x.setFillColor(None);
        close_x.setPath(Some(as_path(&lines(&[&[(8.0, 8.0), (14.0, 14.0)], &[(14.0, 8.0), (8.0, 14.0)]]))));
        let small = NSFont::systemFontOfSize_weight(12.0, 0.0);
        let query_bg = shape(&content);
        let query_text = text_layer(&content, &small, 2.0);
        let tab_bg = shape(&content);
        let tab_line = shape(&content);
        tab_line.setFillColor(None);
        let tab_text = text_layer(&content, &NSFont::systemFontOfSize_weight(11.0, 0.0), 2.0);
        let tab_chevron = shape(&content);
        tab_chevron.setLineWidth(1.4 * 10.0 / 12.0);
        tab_chevron.setLineCap(unsafe { kCALineCapRound });
        tab_chevron.setFillColor(None);
        let body_bg = shape(&content);
        let body_text = text_layer(&content, &small, 2.0);
        CardLayers {
            card, viewport, fade, content, close, close_x, query_bg, query_text, tab_bg, tab_line, tab_text,
            tab_chevron, body_bg, body_text, table: Vec::new(), built: None, fade_key: None, last_body: String::new(),
            tab_rect: None, card_h: 0.0, content_h: 0.0, scroll: 0.0, card_x: 0.0, card_y: 0.0, scale: 2.0,
        }
    }

    pub fn set_scale(&mut self, scale: f64) {
        self.scale = scale;
        for l in [&*self.card, &*self.viewport, &**self.fade, &*self.content, &*self.close, &**self.close_x,
            &**self.query_bg, &**self.query_text, &**self.tab_bg, &**self.tab_line, &**self.tab_text,
            &**self.tab_chevron, &**self.body_bg, &**self.body_text] {
            l.setContentsScale(scale);
        }
        for l in &self.table { l.setContentsScale(scale); }
    }

    /// Frees the table layers and strings once the card is gone.
    pub fn clear(&mut self) {
        if self.built.is_none() && self.card.isHidden() { return; }
        for l in self.table.drain(..) { l.removeFromSuperlayer(); }
        for t in [&self.query_text, &self.body_text, &self.tab_text] { set_text(t, ""); }
        self.last_body.clear();
        self.built = None;
        self.scroll = 0.0;
        self.card.setHidden(true);
        super::return_free_memory();
    }

    fn full_body(flow: &CardFlow) -> String {
        match &flow.label { Some(l) => l.clone(), None => flow.tokens.iter().map(|t| t.text.as_str()).collect() }
    }

    fn fit(&mut self, max_h: f64) -> f64 {
        self.card_h = self.content_h.min(max_h).max(60.0);
        self.scroll = self.scroll.clamp(0.0, (self.content_h - self.card_h).max(0.0));
        self.card_h
    }

    /// Lays the card out for its current content and returns the card height, capped at `max_h`.
    pub fn layout(&mut self, flow: &CardFlow, p: &'static Palette, max_h: f64) -> f64 {
        if self.built == Some((flow.generation, p as *const Palette)) { return self.fit(max_h); }
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        for l in self.table.drain(..) { l.removeFromSuperlayer(); }
        let mut y = PAD_TOP;
        let small = NSFont::systemFontOfSize_weight(12.0, 0.0);
        let query = flow.query_display();
        let show_query = flow.has_query && !query.is_empty();
        let long = show_query && flow.query_long();
        for l in [&**self.query_bg, &**self.query_text] { l.setHidden(!show_query); }
        for l in [&**self.tab_bg, &**self.tab_line, &**self.tab_text, &**self.tab_chevron] { l.setHidden(!long); }
        self.tab_rect = None;
        if show_query {
            let (tw, th) = measure(&query, &small, CONTENT_W * 0.9 - 2.0 * BUBBLE_PAD.1 - 2.0);
            let label = if flow.query_expanded { "Show less" } else { "Show more" };
            let lw = measure(label, &NSFont::systemFontOfSize_weight(11.0, 0.0), 1.0e4).0;
            let tab_w = 12.0 + lw + 5.0 + 10.0 + 11.0;
            let bw = (tw + 2.0 * BUBBLE_PAD.1 + 2.0).max(if long { tab_w + 8.0 } else { 0.0 });
            let bh = th + BUBBLE_PAD.0 + QUERY_PAD_BOTTOM + 2.0;
            let x = PAD_LEFT + CONTENT_W - bw;
            let path = rounded_path(x + 0.5, y + 0.5, bw - 1.0, bh - 1.0, [10.5, 10.5, 2.5, 10.5]);
            self.query_bg.setPath(Some(as_path(&path)));
            self.query_bg.setFillColor(Some(&cg(p.user_bubble)));
            self.query_bg.setStrokeColor(Some(&cg(p.user_border)));
            set_text(&self.query_text, &query);
            self.query_text.setFrame(rect(x + 1.0 + BUBBLE_PAD.1, y + 1.0 + BUBBLE_PAD.0, tw, th));
            self.query_text.setForegroundColor(Some(&cg(p.ink)));
            if long { self.layout_tab(p, label, (x, y + bh - TAB_H, tab_w, lw)); }
            y += bh + 8.0;
        }
        let body = Self::full_body(flow);
        let bubble = flow.has_query;
        let font = if bubble { small } else { NSFont::systemFontOfSize_weight(12.5, 0.0) };
        let max_w = if bubble { CONTENT_W * 0.88 - 2.0 * BUBBLE_PAD.1 - 2.0 } else { CONTENT_W };
        let (tw, th) = measure(&body, &font, max_w);
        set_font(&self.body_text, &font);
        let inset = if bubble { (BUBBLE_PAD.0 + 1.0, BUBBLE_PAD.1 + 1.0) } else { (0.0, 0.0) };
        let (bw, bh) = (tw + 2.0 * inset.1, th + 2.0 * inset.0);
        self.body_bg.setHidden(!bubble || body.is_empty());
        let path = rounded_path(PAD_LEFT + 0.5, y + 0.5, bw - 1.0, bh - 1.0, [10.5, 10.5, 10.5, 2.5]);
        self.body_bg.setPath(Some(as_path(&path)));
        self.body_bg.setFillColor(Some(&cg(p.bot_bubble)));
        self.body_bg.setStrokeColor(Some(&cg(p.bot_border)));
        let body_w = if bubble { tw } else { CONTENT_W };
        self.body_text.setFrame(rect(PAD_LEFT + inset.1, y + inset.0, body_w, th));
        self.last_body = String::from("\u{0}");
        y += bh;
        if !flow.rows.is_empty() { y = self.build_table(flow, p, y + 10.0); }
        self.content_h = y + PAD_BOTTOM;
        self.built = Some((flow.generation, p as *const Palette));
        CATransaction::commit();
        self.fit(max_h)
    }

    /// The Show more / Show less tab in the bubble's lower-left corner.
    fn layout_tab(&mut self, p: &Palette, label: &str, (x, y, w, lw): (f64, f64, f64, f64)) {
        self.tab_rect = Some((x, y, w, TAB_H));
        let fill = rounded_path(x + 1.0, y, w - 1.0, TAB_H - 1.0, [0.0, 12.0, 0.0, 10.0]);
        self.tab_bg.setPath(Some(as_path(&fill)));
        self.tab_bg.setFillColor(Some(&cg(p.user_bubble)));
        let edge = CGMutablePath::new();
        unsafe {
            CGMutablePath::move_to_point(Some(&edge), std::ptr::null(), x + 1.0, y + 0.5);
            CGMutablePath::add_arc_to_point(Some(&edge), std::ptr::null(), x + w - 0.5, y + 0.5, x + w - 0.5, y + TAB_H, 12.0);
            CGMutablePath::add_line_to_point(Some(&edge), std::ptr::null(), x + w - 0.5, y + TAB_H - 1.0);
        }
        self.tab_line.setPath(Some(as_path(&edge)));
        self.tab_line.setStrokeColor(Some(&cg(Gray { level: p.glow.level, alpha: 0.2 })));
        set_text(&self.tab_text, label);
        self.tab_text.setForegroundColor(Some(&cg(p.ink)));
        self.tab_text.setFrame(rect(x + 12.0, y + (TAB_H - 14.0) / 2.0, lw, 14.0));
        let (cx, cy, s) = (x + 12.0 + lw + 5.0, y + (TAB_H - 10.0) / 2.0, 10.0 / 12.0);
        let pts: [(f64, f64); 3] = if label == "Show less" { [(2.0, 8.0), (6.0, 4.0), (10.0, 8.0)] } else { [(2.0, 4.0), (6.0, 8.0), (10.0, 4.0)] };
        let pts = pts.map(|(a, b)| (cx + a * s, cy + b * s));
        self.tab_chevron.setPath(Some(as_path(&lines(&[&pts]))));
        self.tab_chevron.setStrokeColor(Some(&cg(p.ink)));
    }

    fn build_table(&mut self, flow: &CardFlow, p: &Palette, top: f64) -> f64 {
        let n = flow.columns.len().max(flow.rows.iter().map(Vec::len).max().unwrap_or(0));
        if n == 0 { return top; }
        let head_font = NSFont::systemFontOfSize_weight(10.5, 0.4);
        let cell_font = NSFont::systemFontOfSize_weight(11.5, 0.0);
        let mono_font = NSFont::monospacedSystemFontOfSize_weight(11.5, 0.0);
        let font_of = |row: Option<usize>, c: usize| if row.is_none() { &head_font } else if c + 1 == n { &mono_font } else { &cell_font };
        let header: Vec<String> = (0..n).map(|c| flow.columns.get(c).map(|s| s.to_uppercase()).unwrap_or_default()).collect();
        let rows: Vec<(Option<usize>, &[String])> = std::iter::once((None, header.as_slice()))
            .chain(flow.rows.iter().enumerate().map(|(i, r)| (Some(i), r.as_slice()))).collect();
        let mut widths = vec![0.0f64; n];
        for (row, cells) in &rows {
            for (c, w) in widths.iter_mut().enumerate() {
                let text = cells.get(c).map(String::as_str).unwrap_or("");
                *w = w.max(measure(text, font_of(*row, c), 1.0e4).0 + 12.0);
            }
        }
        let total: f64 = widths.iter().sum();
        if total <= CONTENT_W { widths[0] += CONTENT_W - total; } else {
            let fixed = widths[n - 1].min(CONTENT_W * 0.4);
            let rest: f64 = widths[..n - 1].iter().sum();
            for w in widths[..n - 1].iter_mut() { *w *= (CONTENT_W - fixed) / rest.max(1.0); }
            widths[n - 1] = if n == 1 { CONTENT_W } else { fixed };
        }
        let mut y = top;
        for (i, (row, cells)) in rows.iter().enumerate() {
            let mut x = PAD_LEFT;
            let mut row_h: f64 = 0.0;
            for (c, w) in widths.iter().enumerate() {
                let text = cells.get(c).map(String::as_str).unwrap_or("");
                let font = font_of(*row, c);
                let (_, th) = measure(text, font, w - 12.0);
                let layer = text_layer(&self.content, font, self.scale);
                set_text(&layer, text);
                layer.setForegroundColor(Some(&cg(if row.is_none() { p.muted } else { p.ink })));
                if c + 1 == n && n > 1 { layer.setAlignmentMode(unsafe { kCAAlignmentRight }); }
                layer.setFrame(rect(x + 6.0, y + 4.0, w - 12.0, th));
                row_h = row_h.max(th + 8.0);
                self.table.push(Retained::into_super(layer));
                x += w;
            }
            y += row_h;
            if i + 1 == rows.len() { break; }
            let line = CALayer::new();
            line.setFrame(rect(PAD_LEFT, y - 1.0, CONTENT_W, 1.0));
            line.setBackgroundColor(Some(&cg(p.border)));
            self.content.addSublayer(&line);
            self.table.push(line);
        }
        y
    }

    /// Fades the content under the top edge unless scrolled to the top (22 px), and
    /// under the bottom edge unless scrolled to the end (26 px), like the old CSS mask.
    fn set_fade(&mut self, top: bool, bottom: bool, h: f64) {
        let key = (top, bottom, h.round() as i64);
        if self.fade_key == Some(key) { return; }
        self.fade_key = Some(key);
        let (solid, clear) = (cg(Gray { level: 0.0, alpha: 1.0 }), cg(Gray { level: 0.0, alpha: 0.0 }));
        let colors = [if top { &clear } else { &solid }, &solid, &solid, if bottom { &clear } else { &solid }];
        let objects: Vec<&AnyObject> = colors.iter().map(|c| unsafe { &*(CFRetained::as_ptr(c).as_ptr() as *const AnyObject) }).collect();
        let h = h.max(1.0);
        let stops = [0.0, (22.0 / h).min(0.5), (1.0 - 26.0 / h).max(0.5), 1.0].map(NSNumber::new_f64);
        unsafe {
            self.fade.setColors(Some(&NSArray::from_slice(&objects)));
            self.fade.setLocations(Some(&NSArray::from_retained_slice(&stops)));
        }
    }

    /// Updates the visible card. `card_x`, `card_y` are the card's top-left in window
    /// coordinates and `slot_y` is the pill slot's top: a new card slides in from the pill's side.
    pub fn render(&mut self, flow: &CardFlow, p: &Palette, card_x: f64, card_y: f64, slot_y: f64, now: f64) {
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        (self.card_x, self.card_y) = (card_x, card_y);
        let entering = self.card.isHidden();
        self.card.setHidden(false);
        self.card.setFrame(rect(card_x, card_y, CARD_W, self.card_h));
        self.card.setBackgroundColor(Some(&cg(p.fill)));
        self.card.setBorderColor(Some(&cg(if flow.thinking { p.think_border } else { p.speak_border })));
        self.viewport.setFrame(rect(0.0, 0.0, CARD_W, self.card_h));
        self.fade.setFrame(rect(0.0, 0.0, CARD_W, self.card_h));
        let max = (self.content_h - self.card_h).max(0.0);
        self.set_fade(self.scroll > 0.5, self.scroll < max - 0.5, self.card_h);
        self.content.setFrame(rect(0.0, -self.scroll, CARD_W, self.content_h));
        let body = flow.body();
        if body != self.last_body { set_text(&self.body_text, &body); self.last_body = body; }
        let ink = if flow.label.is_some() { p.muted } else { p.ink };
        self.body_text.setForegroundColor(Some(&cg(ink)));
        self.body_text.setOpacity(if flow.thinking { think_pulse(now) as f32 } else { 1.0 });
        let hot = flow.close_hovered;
        self.close.setFrame(rect(CARD_W - 28.0, 6.0, 22.0, 22.0));
        self.close.setBackgroundColor(Some(&cg(if hot { p.close_hover_bg } else { p.fill })));
        self.close.setBorderColor(Some(&cg(if hot { p.close_hover_border } else { p.close_border })));
        self.close_x.setFrame(rect(0.0, 0.0, 22.0, 22.0));
        self.close_x.setStrokeColor(Some(&cg(if hot { p.close_hover_ink } else { p.muted })));
        CATransaction::commit();
        CATransaction::begin();
        CATransaction::setDisableActions(entering);
        CATransaction::setAnimationDuration(0.3);
        self.card.setOpacity(if flow.fading { 0.0 } else { 1.0 });
        CATransaction::commit();
        if entering { slide_in(&self.card, if card_y < slot_y { ENTER_RISE } else { -ENTER_RISE }); }
    }

    /// Natural scrolling: a positive delta moves the content down, toward the top.
    pub fn scroll_by(&mut self, dy: f64) -> bool {
        let max = (self.content_h - self.card_h).max(0.0);
        let next = (self.scroll - dy).clamp(0.0, max);
        let moved = next != self.scroll;
        self.scroll = next;
        moved
    }

    /// What a window-local point is over.
    pub fn hit(&self, x: f64, y: f64) -> CardHit {
        let (cx, cy) = (x - self.card_x, y - self.card_y);
        if cx < 0.0 || cy < 0.0 || cx >= CARD_W || cy >= self.card_h { return CardHit::Outside; }
        if cx >= CARD_W - 28.0 && cx < CARD_W - 6.0 && cy >= 6.0 && cy < 28.0 { return CardHit::Close; }
        let sy = cy + self.scroll;
        if let Some((qx, qy, qw, qh)) = self.tab_rect {
            if cx >= qx && cx < qx + qw && sy >= qy && sy < qy + qh { return CardHit::Query; }
        }
        CardHit::Card
    }
}
