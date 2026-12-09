//! Core Animation layers for the reply card: query bubble, body text, a table as
//! aligned columns, the close X and scrolling. Text is measured with Core Text inside
//! an autorelease pool, and table layers are freed whenever the card changes or closes.

use super::card_flow::CardFlow;
use super::palette::{think_pulse, Gray, Palette};
use super::pill_layers::{cg, rect, set_font, set_text};
use objc2::rc::{autoreleasepool, Retained};
use objc2::runtime::AnyObject;
use objc2::AnyThread;
use objc2_app_kit::{NSFont, NSFontAttributeName};
use objc2_core_foundation::{CFAttributedString, CFRange, CGSize};
use objc2_core_graphics::CGPath;
use objc2_core_text::CTFramesetter;
use objc2_foundation::{NSAttributedString, NSDictionary, NSString};
use objc2_quartz_core::{kCAAlignmentRight, kCALineCapRound, CALayer, CAShapeLayer, CATextLayer, CATransaction};

pub const WIN_W: f64 = 380.0;
pub const CARD_X: f64 = 16.0;
pub const CARD_W: f64 = 348.0;
/// Space the window needs besides the card: 8 gap, 32 pill slot, 44 edge inset.
pub const WIN_EXTRA: f64 = 84.0;
const PAD_TOP: f64 = 28.0;
const PAD_RIGHT: f64 = 38.0;
const PAD_BOTTOM: f64 = 25.0;
const PAD_LEFT: f64 = 16.0;
const CONTENT_W: f64 = CARD_W - PAD_LEFT - PAD_RIGHT;
const BUBBLE_PAD: (f64, f64) = (6.0, 10.0);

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

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CardHit { Outside, Card, Close, Query }

fn text_layer(parent: &CALayer, font: &NSFont, scale: f64) -> Retained<CATextLayer> {
    let layer = CATextLayer::new();
    set_font(&layer, font);
    layer.setWrapped(true);
    layer.setContentsScale(scale);
    parent.addSublayer(&layer);
    layer
}

pub struct CardLayers {
    card: Retained<CALayer>,
    content: Retained<CALayer>,
    close: Retained<CALayer>,
    close_x: Retained<CAShapeLayer>,
    query_bg: Retained<CALayer>,
    query_text: Retained<CATextLayer>,
    body_bg: Retained<CALayer>,
    body_text: Retained<CATextLayer>,
    table: Vec<Retained<CALayer>>,
    built: Option<(u64, *const Palette)>,
    last_body: String,
    query_rect: (f64, f64, f64, f64),
    pub card_h: f64,
    pub content_h: f64,
    pub scroll: f64,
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
        root.addSublayer(&card);
        let content = CALayer::new();
        card.addSublayer(&content);
        let close = CALayer::new();
        close.setCornerRadius(11.0);
        close.setBorderWidth(1.0);
        card.addSublayer(&close);
        let close_x = CAShapeLayer::new();
        close_x.setLineWidth(1.4);
        close_x.setLineCap(unsafe { kCALineCapRound });
        close_x.setFillColor(None);
        let path = objc2_core_graphics::CGMutablePath::new();
        unsafe {
            objc2_core_graphics::CGMutablePath::move_to_point(Some(&path), std::ptr::null(), 7.5, 7.5);
            objc2_core_graphics::CGMutablePath::add_line_to_point(Some(&path), std::ptr::null(), 14.5, 14.5);
            objc2_core_graphics::CGMutablePath::move_to_point(Some(&path), std::ptr::null(), 14.5, 7.5);
            objc2_core_graphics::CGMutablePath::add_line_to_point(Some(&path), std::ptr::null(), 7.5, 14.5);
        }
        let as_path: &CGPath = &path;
        close_x.setPath(Some(as_path));
        close.addSublayer(&close_x);
        let base = NSFont::systemFontOfSize_weight(12.5, 0.0);
        let query_bg = CALayer::new();
        query_bg.setCornerRadius(12.0);
        query_bg.setBorderWidth(1.0);
        content.addSublayer(&query_bg);
        let query_text = text_layer(&content, &base, 2.0);
        let body_bg = CALayer::new();
        body_bg.setCornerRadius(12.0);
        body_bg.setBorderWidth(1.0);
        content.addSublayer(&body_bg);
        let body_text = text_layer(&content, &base, 2.0);
        CardLayers {
            card, content, close, close_x, query_bg, query_text, body_bg, body_text, table: Vec::new(),
            built: None, last_body: String::new(), query_rect: (0.0, 0.0, 0.0, 0.0),
            card_h: 0.0, content_h: 0.0, scroll: 0.0, card_y: 0.0, scale: 2.0,
        }
    }

    pub fn set_scale(&mut self, scale: f64) {
        self.scale = scale;
        for l in [&*self.card, &*self.content, &*self.close, &**self.close_x, &*self.query_bg, &**self.query_text, &*self.body_bg, &**self.body_text] {
            l.setContentsScale(scale);
        }
        for l in &self.table { l.setContentsScale(scale); }
    }

    /// Frees the table layers and strings once the card is gone.
    pub fn clear(&mut self) {
        if self.built.is_none() && self.card.isHidden() { return; }
        for l in self.table.drain(..) { l.removeFromSuperlayer(); }
        set_text(&self.query_text, "");
        set_text(&self.body_text, "");
        self.last_body.clear();
        self.built = None;
        self.scroll = 0.0;
        self.card.setHidden(true);
        super::return_free_memory();
    }

    fn full_body(flow: &CardFlow) -> String {
        match &flow.label { Some(l) => l.clone(), None => flow.tokens.iter().map(|t| t.text.as_str()).collect() }
    }

    /// Lays the card out for its current content and returns the card height, capped at `max_h`.
    pub fn layout(&mut self, flow: &CardFlow, p: &'static Palette, max_h: f64) -> f64 {
        if self.built == Some((flow.generation, p as *const Palette)) { return self.card_h; }
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        for l in self.table.drain(..) { l.removeFromSuperlayer(); }
        let mut y = PAD_TOP;
        let small = NSFont::systemFontOfSize_weight(12.0, 0.0);
        let query = flow.query_display();
        let show_query = flow.has_query && !query.is_empty();
        self.query_bg.setHidden(!show_query);
        self.query_text.setHidden(!show_query);
        if show_query {
            let (tw, th) = measure(&query, &small, CONTENT_W * 0.9 - 2.0 * BUBBLE_PAD.1);
            let bw = tw + 2.0 * BUBBLE_PAD.1;
            let x = PAD_LEFT + CONTENT_W - bw;
            set_font(&self.query_text, &small);
            set_text(&self.query_text, &query);
            self.query_bg.setFrame(rect(x, y, bw, th + 2.0 * BUBBLE_PAD.0));
            self.query_text.setFrame(rect(x + BUBBLE_PAD.1, y + BUBBLE_PAD.0, tw, th));
            self.query_text.setForegroundColor(Some(&cg(p.ink)));
            self.query_bg.setBackgroundColor(Some(&cg(p.user_bubble)));
            self.query_bg.setBorderColor(Some(&cg(p.user_border)));
            self.query_rect = (x, y, bw, th + 2.0 * BUBBLE_PAD.0);
            y += th + 2.0 * BUBBLE_PAD.0 + 8.0;
        }
        let body = Self::full_body(flow);
        let bubble = flow.has_query;
        let font = if bubble { small } else { NSFont::systemFontOfSize_weight(12.5, 0.0) };
        let max_w = if bubble { CONTENT_W * 0.88 - 2.0 * BUBBLE_PAD.1 } else { CONTENT_W };
        let (tw, th) = measure(&body, &font, max_w);
        set_font(&self.body_text, &font);
        let inset = if bubble { BUBBLE_PAD } else { (0.0, 0.0) };
        self.body_bg.setHidden(!bubble || body.is_empty());
        self.body_bg.setFrame(rect(PAD_LEFT, y, tw + 2.0 * inset.1, th + 2.0 * inset.0));
        self.body_bg.setBackgroundColor(Some(&cg(p.bot_bubble)));
        self.body_bg.setBorderColor(Some(&cg(p.bot_border)));
        let body_w = if bubble { tw } else { CONTENT_W };
        self.body_text.setFrame(rect(PAD_LEFT + inset.1, y + inset.0, body_w, th));
        self.last_body = String::from("\u{0}");
        y += th + 2.0 * inset.0;
        if !flow.rows.is_empty() { y = self.build_table(flow, p, y + 10.0); }
        self.content_h = y + PAD_BOTTOM;
        self.card_h = self.content_h.min(max_h).max(60.0);
        self.scroll = self.scroll.clamp(0.0, (self.content_h - self.card_h).max(0.0));
        self.built = Some((flow.generation, p as *const Palette));
        CATransaction::commit();
        self.card_h
    }

    fn build_table(&mut self, flow: &CardFlow, p: &Palette, top: f64) -> f64 {
        let n = flow.columns.len().max(flow.rows.iter().map(Vec::len).max().unwrap_or(0));
        if n == 0 { return top; }
        let head_font = NSFont::systemFontOfSize_weight(10.5, 0.4);
        let cell_font = NSFont::systemFontOfSize_weight(11.5, 0.0);
        let mono_font = NSFont::monospacedSystemFontOfSize_weight(11.5, 0.0);
        let font_of = |row: Option<usize>, c: usize| if row.is_none() { &head_font } else if c + 1 == n { &mono_font } else { &cell_font };
        let header: Vec<String> = (0..n).map(|c| flow.columns.get(c).map(|s| s.to_uppercase()).unwrap_or_default()).collect();
        let lines: Vec<(Option<usize>, &[String])> = std::iter::once((None, header.as_slice()))
            .chain(flow.rows.iter().enumerate().map(|(i, r)| (Some(i), r.as_slice()))).collect();
        let mut widths = vec![0.0f64; n];
        for (row, cells) in &lines {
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
        for (row, cells) in &lines {
            let mut x = PAD_LEFT;
            let mut row_h: f64 = 0.0;
            let mut made = Vec::new();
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
                made.push(Retained::into_super(layer));
                x += w;
            }
            self.table.extend(made);
            y += row_h;
            let line = CALayer::new();
            line.setFrame(rect(PAD_LEFT, y, CONTENT_W, 1.0));
            line.setBackgroundColor(Some(&cg(if row.is_none() { p.bot_border } else { Gray { alpha: p.bot_border.alpha * 0.6, ..p.bot_border } })));
            self.content.addSublayer(&line);
            self.table.push(line);
        }
        y
    }

    /// Updates the visible card. `card_y` is the card top in window coordinates.
    pub fn render(&mut self, flow: &CardFlow, p: &Palette, card_y: f64, now: f64) {
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        self.card_y = card_y;
        self.card.setHidden(false);
        self.card.setFrame(rect(CARD_X, card_y, CARD_W, self.card_h));
        self.card.setBackgroundColor(Some(&cg(p.fill)));
        self.card.setBorderColor(Some(&cg(p.close_border)));
        self.content.setFrame(rect(0.0, -self.scroll, CARD_W, self.content_h));
        let body = flow.body();
        if body != self.last_body { set_text(&self.body_text, &body); self.last_body = body; }
        let ink = if flow.label.is_some() { p.muted } else { p.ink };
        self.body_text.setForegroundColor(Some(&cg(ink)));
        self.body_text.setOpacity(if flow.thinking { think_pulse(now) as f32 } else { 1.0 });
        let hot = flow.close_hovered;
        self.close.setFrame(rect(CARD_W - 28.0, 6.0, 22.0, 22.0));
        self.close.setBackgroundColor(Some(&cg(if hot { p.close_hover_bg } else { Gray { alpha: 0.0, ..p.fill } })));
        self.close.setBorderColor(Some(&cg(if hot { p.close_hover_border } else { p.close_border })));
        self.close_x.setFrame(rect(0.0, 0.0, 22.0, 22.0));
        self.close_x.setStrokeColor(Some(&cg(if hot { p.close_hover_ink } else { p.muted })));
        CATransaction::commit();
        CATransaction::begin();
        CATransaction::setAnimationDuration(0.3);
        self.card.setOpacity(if flow.fading { 0.0 } else { 1.0 });
        CATransaction::commit();
    }

    pub fn scroll_by(&mut self, dy: f64) -> bool {
        let max = (self.content_h - self.card_h).max(0.0);
        let next = (self.scroll - dy).clamp(0.0, max);
        let moved = next != self.scroll;
        self.scroll = next;
        moved
    }

    /// What a window-local point is over.
    pub fn hit(&self, x: f64, y: f64) -> CardHit {
        let (cx, cy) = (x - CARD_X, y - self.card_y);
        if cx < 0.0 || cy < 0.0 || cx >= CARD_W || cy >= self.card_h { return CardHit::Outside; }
        if cx >= CARD_W - 28.0 && cx < CARD_W - 6.0 && cy >= 6.0 && cy < 28.0 { return CardHit::Close; }
        let (qx, qy, qw, qh) = self.query_rect;
        let sy = cy + self.scroll;
        if !self.query_bg.isHidden() && cx >= qx && cx < qx + qw && sy >= qy && sy < qy + qh { return CardHit::Query; }
        CardHit::Card
    }
}
