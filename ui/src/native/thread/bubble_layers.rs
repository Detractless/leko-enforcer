//! Core Animation layers for every turn of the thread: user bubble with its Show more
//! tab, reply bubble and table. All turns are rebuilt together when the thread changes;
//! only the newest reply's text layer changes per frame while the words appear. The text
//! is laid out at its full size, so the bubble never reflows while it fills.

use crate::native::palette::{Gray, Palette};
use crate::native::term_hints::TermHints;
use super::column_parts::part_backing::{backing, set_box, solid_shape, Part, TABLE_RADIUS};
use super::column_parts::{user_left, REPLY_SHARE, USER_SHARE};
use super::settle_bubble::{draw_icon, GAP, ICON};
use crate::native::inline_rules::card_shell::shell_layers::{measure_rich, rich, set_rich};
use crate::native::pill_layers::{as_path, cg, lines, measure, rect, rounded_path, set_text, shape, text_layer};
use super::reply_thumbs::{reply_ratings::Rating, thumb_row::ThumbRows};
use objc2::rc::Retained;
use objc2_foundation::NSMutableAttributedString;
use objc2::Message;
use objc2_app_kit::NSFont;
use objc2_core_graphics::CGMutablePath;
use objc2_quartz_core::{kCAAlignmentRight, kCALineCapRound, CALayer, CATextLayer};

/// The column's side margin and content width, from the one size source.
pub use crate::corner_column::{CONTENT_W, SIDE as PAD_LEFT};
const BUBBLE_PAD: (f64, f64) = (6.0, 10.0);
/// The user bubble keeps room under its text for the Show more tab.
const QUERY_PAD_BOTTOM: f64 = 30.0;
const TAB_H: f64 = 22.0;
const TOP_PAD: f64 = 4.0;
const TURN_GAP: f64 = 14.0;
pub const PAD_BOTTOM: f64 = 25.0;
/// Room kept under the newest words so they clear the bottom fade.
pub const FOLLOW_ROOM: f64 = 28.0;

/// One turn to draw. `live` marks the newest turn, whose reply text fills in per frame.
#[derive(Clone, Debug, Default)]
pub struct Block {
    pub query: String,
    pub expanded: bool,
    pub long: bool,
    pub reply: String,
    pub label: bool,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub live: bool,
    /// A finished reply's rating, drawn as a thumbs row under it; none while it streams.
    pub thumbs: Option<Rating>,
    /// A faint note tag beside the thumbs ("Adding a note", "Note saved").
    pub tag: Option<&'static str>,
    /// The Rule Form or Rules Table drawn under the reply bubble.
    pub inline: Option<crate::native::inline_rules::RuleViews>,
    /// An outcome or settle icon that starts the reply bubble.
    pub icon: Option<String>,
}

/// True when the turn puts anything on screen: a question, a reply, a table, a rule card, an icon or thumbs.
fn draws(b: &Block) -> bool {
    !b.query.is_empty() || !b.reply.is_empty() || !b.rows.is_empty() || b.icon.is_some() || b.thumbs.is_some() || b.inline.as_ref().is_some_and(|v| !v.is_empty())
}

/// A usage card's sentence with its time in bold: the lead, the time and the tail in one line.
fn headline(parts: &[String; 3], ink: Gray) -> Retained<NSMutableAttributedString> {
    rich(&[(&parts[0], 0.0), (&parts[1], 0.4), (&parts[2], 0.0)], 12.0, ink)
}

/// What a build learned: the content height, the Show more tab and where the live text sits.
#[derive(Clone, Copy, Debug, Default)]
pub struct Built {
    pub content_h: f64,
    pub tab: Option<(f64, f64, f64, f64)>,
}

pub struct BubbleLayers {
    content: Retained<CALayer>,
    layers: Vec<Retained<CALayer>>,
    live: Option<Retained<CATextLayer>>,
    live_font: Option<Retained<NSFont>>,
    live_at: (f64, f64, f64),
    /// The top of the newest reply when it is a rule card (so a tall card stops with its top in
    /// view); infinite for plain replies, which follow their newest line.
    pub live_top: f64,
    last_body: String,
    /// The newest reply bubble's full text, frame and scale, underlined once fully revealed.
    live_hint: Option<(String, (f64, f64, f64, f64), f64)>,
    /// A live usage card's own sentence in its three parts, and how many words the reply says.
    /// The card's line follows these, so a pick that changes the sentence shows at once.
    live_parts: Option<([String; 3], usize)>,
    pub hints: TermHints,
    pub thumbs: ThumbRows,
    pub inline: crate::native::inline_rules::card_shell::shell_layers::InlineLayers,
    pub count: usize,
    /// What each reply drew, for the debug probe: card or bubble, its icon and its words.
    pub drawn: Vec<serde_json::Value>,
}

impl BubbleLayers {
    pub fn new(content: &CALayer) -> BubbleLayers {
        BubbleLayers { content: content.retain(), layers: Vec::new(), live: None, live_font: None, live_at: (0.0, 0.0, 0.0), live_top: f64::INFINITY, last_body: String::new(), live_hint: None, live_parts: None, hints: TermHints::default(), thumbs: ThumbRows::default(), inline: Default::default(), count: 0, drawn: Vec::new() }
    }

    /// Frees every bubble layer and its text.
    pub fn clear(&mut self) {
        for l in self.layers.drain(..) { l.removeFromSuperlayer(); }
        self.thumbs.clear();
        self.inline.reset();
        (self.live, self.live_font, self.live_hint, self.live_parts, self.count) = (None, None, None, None, 0);
        self.last_body.clear();
        self.live_top = f64::INFINITY;
        self.hints.clear_marks();
        self.drawn.clear();
    }

    fn keep(&mut self, layer: &CALayer) { self.layers.push(layer.retain()); }

    /// Rebuilds every turn, top to bottom, and reports the content height.
    pub fn build(&mut self, blocks: &[Block], p: &Palette, scale: f64) -> Built {
        self.clear();
        self.count = blocks.len();
        let small = NSFont::systemFontOfSize_weight(12.0, 0.0);
        let mut built = Built::default();
        let mut y = TOP_PAD;
        for (i, b) in blocks.iter().enumerate() {
            if !b.query.is_empty() { y = self.user_bubble(b, p, y, &small, scale, &mut built); }
            y = self.reply(b, p, y, &small, scale);
            if let Some(rating) = b.thumbs { y = self.thumbs.add(&self.content, i, y, rating, b.tag, p, scale); }
            y += TURN_GAP;
        }
        // A thread that draws nothing has no height, so the column is the bar alone.
        built.content_h = if blocks.iter().any(draws) { y - TURN_GAP + PAD_BOTTOM } else { 0.0 };
        self.last_body = String::from("\u{0}");
        built
    }

    fn user_bubble(&mut self, b: &Block, p: &Palette, y: f64, small: &NSFont, scale: f64, built: &mut Built) -> f64 {
        let tab = b.live && b.long;
        let (tw, th) = measure(&b.query, small, CONTENT_W * USER_SHARE - 2.0 * BUBBLE_PAD.1 - 2.0);
        let label = if b.expanded { "Show less" } else { "Show more" };
        let lw = measure(label, &NSFont::systemFontOfSize_weight(11.0, 0.0), 1.0e4).0;
        let tab_w = 12.0 + lw + 5.0 + 10.0 + 11.0;
        let bw = (tw + 2.0 * BUBBLE_PAD.1 + 2.0).max(if tab { tab_w + 8.0 } else { 0.0 });
        let bh = th + BUBBLE_PAD.0 + if tab { QUERY_PAD_BOTTOM } else { BUBBLE_PAD.0 } + 2.0;
        let x = user_left(bw);
        self.keep(&solid_shape(&self.content, (x, y, bw, bh), [10.5, 10.5, 2.5, 10.5], backing(Part::UserBubble, p), Some(p.user_border), "user-bubble"));
        let text = text_layer(&self.content, small, scale);
        set_text(&text, &b.query);
        text.setFrame(rect(x + 1.0 + BUBBLE_PAD.1, y + 1.0 + BUBBLE_PAD.0, tw, th));
        text.setForegroundColor(Some(&cg(p.ink)));
        self.keep(&text);
        if tab { built.tab = Some(self.tab(p, label, (x, y + bh - TAB_H, tab_w, lw), scale)); }
        y + bh + 8.0
    }

    /// The Show more / Show less tab in the bubble's lower-left corner.
    fn tab(&mut self, p: &Palette, label: &str, (x, y, w, lw): (f64, f64, f64, f64), scale: f64) -> (f64, f64, f64, f64) {
        let bg = shape(&self.content);
        bg.setPath(Some(as_path(&rounded_path(x + 1.0, y, w - 1.0, TAB_H - 1.0, [0.0, 12.0, 0.0, 10.0]))));
        bg.setFillColor(Some(&cg(backing(Part::UserBubble, p))));
        self.keep(&bg);
        let edge = CGMutablePath::new();
        unsafe {
            CGMutablePath::move_to_point(Some(&edge), std::ptr::null(), x + 1.0, y + 0.5);
            CGMutablePath::add_arc_to_point(Some(&edge), std::ptr::null(), x + w - 0.5, y + 0.5, x + w - 0.5, y + TAB_H, 12.0);
            CGMutablePath::add_line_to_point(Some(&edge), std::ptr::null(), x + w - 0.5, y + TAB_H - 1.0);
        }
        let line = shape(&self.content);
        line.setFillColor(None);
        line.setPath(Some(as_path(&edge)));
        line.setStrokeColor(Some(&cg(Gray { level: p.user_border.level, alpha: 0.2 })));
        self.keep(&line);
        let text = text_layer(&self.content, &NSFont::systemFontOfSize_weight(11.0, 0.0), scale);
        set_text(&text, label);
        text.setForegroundColor(Some(&cg(p.ink)));
        text.setFrame(rect(x + 12.0, y + (TAB_H - 14.0) / 2.0, lw, 14.0));
        self.keep(&text);
        let (cx, cy, s) = (x + 12.0 + lw + 5.0, y + (TAB_H - 10.0) / 2.0, 10.0 / 12.0);
        let pts: [(f64, f64); 3] = if label == "Show less" { [(2.0, 8.0), (6.0, 4.0), (10.0, 8.0)] } else { [(2.0, 4.0), (6.0, 8.0), (10.0, 4.0)] };
        let pts = pts.map(|(a, b)| (cx + a * s, cy + b * s));
        let chevron = shape(&self.content);
        chevron.setLineWidth(1.4 * 10.0 / 12.0);
        chevron.setLineCap(unsafe { kCALineCapRound });
        chevron.setFillColor(None);
        chevron.setPath(Some(as_path(&lines(&[&pts]))));
        chevron.setStrokeColor(Some(&cg(p.ink)));
        self.keep(&chevron);
        (x, y, w, TAB_H)
    }

    /// A reply that carries a rule card: no separate bubble, the card's own prompt holds the words.
    fn card_reply(&mut self, b: &Block, v: &crate::native::inline_rules::RuleViews, p: &Palette, y: f64, scale: f64) -> f64 {
        let font = NSFont::systemFontOfSize_weight(12.0, 0.0);
        let (said, parts) = (v.prompt_text(&b.reply), v.prompt_parts());
        let th = parts.map_or_else(|| measure(said, &font, CONTENT_W - 28.0).1, |parts| measure_rich(&headline(parts, p.ink), CONTENT_W - 28.0).1);
        let bottom = self.inline.draw(&self.content, &mut self.layers, v, p, y, th, scale);
        self.drawn.push(serde_json::json!({ "card": true, "live": b.live, "text": said }));
        // A rule's page takes the whole card: its first line left with the list, drawn by the card.
        let (at, ink) = (self.inline.prompt, crate::native::inline_rules::card_shell::shell_layers::g255(p.ink));
        let text = text_layer(&self.content, &font, scale);
        text.setFrame(rect(at.0, at.1, at.2, th));
        text.setForegroundColor(Some(&cg(p.ink)));
        if v.prompt_hidden() {
            text.setHidden(true);
        } else if b.live {
            // A usage sentence has no terms to ask about, and its words are the card's, not the reply's.
            self.live_parts = parts.map(|parts| (parts.clone(), b.reply.split_whitespace().count()));
            if parts.is_none() { self.live_hint = Some((said.to_string(), (at.0, at.1, at.2, th), scale)); }
            self.live_at = (at.1, at.2, 0.0);
            self.live_top = y;
            self.live_font = Some(font);
            self.live = Some(text.clone());
        } else if let Some(parts) = parts {
            set_rich(&text, &headline(parts, p.ink));
        } else {
            set_text(&text, said);
        }
        self.keep(&text);
        // Terms in a card's wrapped values are asked about like those in the prompt: the dark ones,
        // and the gray values on a rule's page. Nothing is marked while a page slides.
        let asked = |f: &serde_json::Value| f["kind"] == "text" && f["wrap"] == true && !v.slide_moving() && (f["ink"] == ink || (v.prompt_hidden() && f["right"] == true));
        let values: Vec<(crate::native::Rect, String, f64, bool, bool)> = self.inline.facts.iter().filter(|(_, f)| asked(f))
            .filter_map(|(r, f)| Some((*r, f["text"].as_str()?.to_string(), f["pt"].as_f64()?, f["right"] == true, f["ink"] == ink))).collect();
        for (r, t, pt, right, dark) in values { self.hints.underline(&self.content, &t, &NSFont::systemFontOfSize_weight(pt, 0.0), r, right, if dark { p.ink } else { p.muted }, scale); }
        bottom
    }

    fn reply(&mut self, b: &Block, p: &Palette, y: f64, small: &NSFont, scale: f64) -> f64 {
        if let Some(v) = b.inline.as_ref().filter(|v| !v.is_empty()) { return self.card_reply(b, v, p, y, scale); }
        // With no box behind the thread, every reply sits on its own bubble, a status line too.
        let font = small.retain();
        let lead = if b.icon.is_some() { ICON + GAP } else { 0.0 };
        let (tw, th) = measure(&b.reply, &font, CONTENT_W * REPLY_SHARE - 2.0 * BUBBLE_PAD.1 - 2.0 - lead);
        let inset = (BUBBLE_PAD.0 + 1.0, BUBBLE_PAD.1 + 1.0);
        let (bw, bh) = (tw + lead + 2.0 * inset.1, th.max(if lead > 0.0 { ICON } else { 0.0 }) + 2.0 * inset.0);
        self.drawn.push(serde_json::json!({ "card": false, "live": b.live, "icon": b.icon, "text": b.reply, "bubble": !b.reply.is_empty() }));
        if !b.reply.is_empty() {
            self.keep(&solid_shape(&self.content, (PAD_LEFT, y, bw, bh), [10.5, 10.5, 10.5, 2.5], backing(Part::ReplyBubble, p), Some(p.bot_border), "reply-bubble"));
        }
        let text = text_layer(&self.content, &font, scale);
        let body_w = tw;
        text.setFrame(rect(PAD_LEFT + inset.1 + lead, y + inset.0, body_w, th));
        if let Some(icon) = b.icon.as_deref() {
            if let Some(l) = draw_icon(&self.content, icon, (PAD_LEFT + inset.1, y + inset.0 + (th.min(15.0) - ICON) / 2.0 + 1.0), p) { self.keep(&l); }
        }
        text.setForegroundColor(Some(&cg(if b.label { p.muted } else { p.ink })));
        // Term hints only in Maeve's finished reply bubbles, never on status labels.
        let frame = (PAD_LEFT + inset.1 + lead, y + inset.0, body_w, th);
        if !b.label && b.live { self.live_hint = Some((b.reply.clone(), frame, scale)); }
        if !b.label && !b.live { self.hints.underline(&self.content, &b.reply, &font, frame, false, p.ink, scale); }
        if b.live {
            self.live_at = (y + inset.0, body_w, inset.0);
            self.live_font = Some(font);
            self.live = Some(text.clone());
        } else {
            set_text(&text, &b.reply);
        }
        self.keep(&text);
        let mut bottom = y + bh;
        if !b.rows.is_empty() { bottom = self.table(b, p, bottom + 10.0, scale); }
        bottom
    }

    /// Shows the revealed words of the newest reply. Returns where they end (or its thumbs
    /// row, once shown), in content coordinates, so the view can keep them in sight.
    pub fn show_body(&mut self, body: &str, ink: Gray, opacity: f32) -> Option<f64> {
        let (layer, font) = (self.live.as_ref()?, self.live_font.as_ref()?);
        if body != self.last_body {
            match &self.live_parts {
                Some((parts, spoken)) => set_rich(layer, &headline(&crate::native::inline_rules::usage_card::headline(parts, body, *spoken), ink)),
                None => set_text(layer, body),
            }
            self.last_body = body.to_string();
            if self.live_hint.as_ref().is_some_and(|(full, ..)| full == body) {
                let (full, frame, scale) = self.live_hint.take().unwrap_or_default();
                self.hints.underline(&self.content, &full, font, frame, false, ink, scale);
            }
        }
        layer.setForegroundColor(Some(&cg(ink)));
        layer.setOpacity(opacity);
        let (top, w, inset) = self.live_at;
        let row = self.thumbs.bottom(self.count.wrapping_sub(1)).unwrap_or(0.0);
        Some((top + measure(body, font, w).1 + inset).max(row).max(self.inline.bottom))
    }

    fn table(&mut self, b: &Block, p: &Palette, top: f64, scale: f64) -> f64 {
        let n = b.columns.len().max(b.rows.iter().map(Vec::len).max().unwrap_or(0));
        if n == 0 { return top; }
        let head_font = NSFont::systemFontOfSize_weight(10.5, 0.4);
        let cell_font = NSFont::systemFontOfSize_weight(11.5, 0.0);
        let mono_font = NSFont::monospacedSystemFontOfSize_weight(11.5, 0.0);
        let font_of = |row: Option<usize>, c: usize| if row.is_none() { &head_font } else if c + 1 == n { &mono_font } else { &cell_font };
        let header: Vec<String> = (0..n).map(|c| b.columns.get(c).map(|s| s.to_uppercase()).unwrap_or_default()).collect();
        let rows: Vec<(Option<usize>, &[String])> = std::iter::once((None, header.as_slice()))
            .chain(b.rows.iter().enumerate().map(|(i, r)| (Some(i), r.as_slice()))).collect();
        let mut widths = vec![0.0f64; n];
        for (row, cells) in &rows {
            for (c, w) in widths.iter_mut().enumerate() {
                *w = w.max(measure(cells.get(c).map(String::as_str).unwrap_or(""), font_of(*row, c), 1.0e4).0 + 12.0);
            }
        }
        let total: f64 = widths.iter().sum();
        if total <= CONTENT_W { widths[0] += CONTENT_W - total; } else {
            let fixed = widths[n - 1].min(CONTENT_W * 0.4);
            let rest: f64 = widths[..n - 1].iter().sum();
            for w in widths[..n - 1].iter_mut() { *w *= (CONTENT_W - fixed) / rest.max(1.0); }
            widths[n - 1] = if n == 1 { CONTENT_W } else { fixed };
        }
        // One rounded solid backing under every cell; it takes its height once the rows are laid.
        let bg = solid_shape(&self.content, (PAD_LEFT, top, CONTENT_W, 0.0), [TABLE_RADIUS; 4], backing(Part::Table, p), Some(p.bot_border), "table-backing");
        self.keep(&bg);
        let mut y = top;
        for (i, (row, cells)) in rows.iter().enumerate() {
            let (mut x, mut row_h) = (PAD_LEFT, 0.0f64);
            for (c, w) in widths.iter().enumerate() {
                let text = cells.get(c).map(String::as_str).unwrap_or("");
                let font = font_of(*row, c);
                let (_, th) = measure(text, font, w - 12.0);
                let layer = text_layer(&self.content, font, scale);
                set_text(&layer, text);
                layer.setForegroundColor(Some(&cg(if row.is_none() { p.muted } else { p.ink })));
                if c + 1 == n && n > 1 { layer.setAlignmentMode(unsafe { kCAAlignmentRight }); }
                layer.setFrame(rect(x + 6.0, y + 4.0, w - 12.0, th));
                row_h = row_h.max(th + 8.0);
                self.keep(&layer);
                x += w;
            }
            y += row_h;
            if i + 1 == rows.len() { break; }
            let line = CALayer::new();
            line.setFrame(rect(PAD_LEFT, y - 1.0, CONTENT_W, 1.0));
            line.setBackgroundColor(Some(&cg(p.border)));
            self.content.addSublayer(&line);
            self.layers.push(line);
        }
        set_box(&bg, (PAD_LEFT, top, CONTENT_W, y - top), [TABLE_RADIUS; 4], true);
        y
    }

    pub fn set_scale(&mut self, scale: f64) {
        for l in &self.layers { l.setContentsScale(scale); }
    }
}
