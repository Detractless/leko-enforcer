//! Core Animation layers for the reply card: the card itself, the message bar's strip,
//! and above it a scrolling thread of bubbles with fade edges and an eased glide to the
//! newest message. Text is measured with Core Text inside an autorelease pool.

use super::card_flow::CardFlow;
use super::footer::footer_layers::FooterLayers;
use super::footer::layout::{column_height, view_height, CHIPS_H};
use super::footer::mode::FooterState;
use super::inline_rules::Hit;
use super::palette::{Gray, Palette};
use super::pill_layers::{cg, named, rect};
use super::thread::bubble_layers::{Block, BubbleLayers, FOLLOW_ROOM};
use super::thread::column_parts::{body_opacity, fade_stops, thumbs_owner};
use super::model_strip::{strip_layers::StripLayers, strip_sizes::{self, StripHit}};
use super::thread::corner_menu::{CornerMenu, TOP_MARGIN};
use super::thread::glide_scroll::{follow_target, Glide};
use super::thread::reply_thumbs::{reply_notes::tag, thumb_row::{shows_thumbs, thumb_hit}};
use super::thread::turns::cut;
use super::thread::Thread;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_core_foundation::CFRetained;
use objc2_foundation::{NSArray, NSNumber};
use objc2_quartz_core::{CAGradientLayer, CALayer, CATransaction};

#[path = "inline_rules/card_hooks.rs"]
mod inline_hooks;

/// The chat column's width. It has no height of its own: it is as tall as its parts.
pub const CARD_W: f64 = crate::corner_column::COLUMN_W;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CardHit { Outside, Card, Bar, Page, Model, Row(usize), Query, Footer(f64, f64), Thumb(usize, bool), Term(usize), Inline(Hit) }

impl CardHit {
    /// Whether the cursor shows a pointing hand here (the footer decides its own).
    pub fn points(self) -> bool { matches!(self, CardHit::Model | CardHit::Row(_) | CardHit::Thumb(..) | CardHit::Term(_) | CardHit::Inline(_)) }
}

pub struct CardLayers {
    card: Retained<CALayer>,
    viewport: Retained<CALayer>,
    fade: Retained<CAGradientLayer>,
    content: Retained<CALayer>,
    bubbles: BubbleLayers,
    strip: StripLayers,
    glide: Glide,
    seen_serial: u64,
    built: Option<(u64, u64, usize, usize, u64)>,
    fade_key: Option<(bool, bool, i64)>,
    tab_rect: Option<(f64, f64, f64, f64)>,
    live_bottom: f64,
    pub footer: FooterLayers,
    /// Height of the footer under the thread, set before `layout`; 0 without options.
    pub footer_h: f64,
    /// The quick-reply chip row's height above the bar, set when the footer is drawn.
    pub chips_h: f64,
    /// Debug pill only: (time, scroll) at every drawn frame, so a test can see the glide.
    pub trace: Option<Vec<(f64, f64)>>,
    pub card_h: f64,
    pub content_h: f64,
    pub scroll: f64,
    pub card_x: f64,
    pub card_y: f64,
    /// The bar's reach to the left of the narrow bar and its drawn width, set in `render`.
    pub page: (f64, f64),
    scale: f64,
}

impl CardLayers {
    pub fn new(root: &CALayer) -> CardLayers {
        // The column root draws nothing itself: no fill, no border, no shadow. Its parts do.
        let card = CALayer::new();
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
        let bubbles = BubbleLayers::new(&content);
        let footer = FooterLayers::new(&card, 2.0);
        let strip = StripLayers::new(&card, 2.0);
        CardLayers {
            card, viewport, fade, content, bubbles, strip, glide: Glide::default(), seen_serial: 0, built: None,
            fade_key: None, tab_rect: None, live_bottom: 0.0, footer, footer_h: 0.0, chips_h: 0.0, trace: None, card_h: 0.0, content_h: 0.0, scroll: 0.0,
            card_x: 0.0, card_y: 0.0, page: (0.0, strip_sizes::BAR_W), scale: 2.0,
        }
    }

    pub fn set_scale(&mut self, scale: f64) {
        self.scale = scale;
        for l in [&*self.card, &*self.viewport, &**self.fade, &*self.content] { l.setContentsScale(scale); }
        self.bubbles.set_scale(scale);
        self.strip.set_scale(scale);
        self.footer.set_scale(scale);
        self.built = None;
    }

    /// Frees every bubble layer and string once the card is gone.
    pub fn clear(&mut self) {
        if self.built.is_none() && self.card.isHidden() { return; }
        self.bubbles.hints.free();
        self.bubbles.clear();
        self.strip.clear();
        self.footer.hide();
        self.footer_h = 0.0;
        self.glide.reset();
        (self.built, self.tab_rect, self.scroll, self.seen_serial, self.live_bottom, self.content_h) = (None, None, 0.0, 0, 0.0, 0.0);
        self.card.setHidden(true);
        super::return_free_memory();
    }

    fn full_body(flow: &CardFlow) -> String {
        match &flow.label { Some(l) => l.clone(), None => flow.tokens.iter().map(|t| t.text.as_str()).collect() }
    }

    /// Every turn to draw: the earlier ones from the thread, then the one on the card.
    fn blocks(flow: &CardFlow, thread: &Thread) -> Vec<Block> {
        let finished = shows_thumbs(flow.text_done, flow.thinking, flow.label.is_some(), flow.has_reply());
        let reply = Self::full_body(flow);
        // Thumbs go under the thread's last reply only; a newest turn that draws nothing is skipped.
        let blank = !flow.has_query && !flow.thinking && reply.is_empty() && flow.rows.is_empty() && thread.rules.is_empty();
        let earlier: Vec<bool> = thread.turns.iter().map(|t| t.has_reply() && t.settle.is_none()).collect();
        let owner = thumbs_owner(&earlier, finished, blank);
        let mut out: Vec<Block> = thread.turns.iter().enumerate()
            .map(|(i, t)| Block { query: cut(&t.query), reply: t.shown().to_string(), icon: t.icon().map(str::to_string), columns: t.columns.clone(), rows: t.rows.clone(), thumbs: (owner == Some(i)).then_some(t.rated.rating), tag: tag(&t.rated, thread.note.as_ref()), ..Block::default() })
            .collect();
        out.push(Block {
            query: if flow.has_query { flow.query_display() } else { String::new() },
            expanded: flow.query_expanded,
            long: flow.has_query && flow.query_long(),
            reply,
            label: flow.label.is_some(),
            columns: flow.columns.clone(),
            rows: flow.rows.clone(),
            live: true,
            icon: thread.rules.outcome.clone(),
            thumbs: (owner == Some(earlier.len())).then_some(thread.live.rating),
            tag: tag(&thread.live, thread.note.as_ref()),
            inline: (!thread.rules.is_empty()).then(|| thread.rules.clone()),
        });
        out
    }

    fn fit(&mut self, max_h: f64) -> f64 {
        self.card_h = column_height(TOP_MARGIN, self.content_h, self.footer_h, max_h, 60.0);
        self.scroll = self.scroll.clamp(0.0, self.max_scroll());
        self.card_h
    }

    fn view_h(&self) -> f64 { view_height(self.card_h, TOP_MARGIN, self.footer_h) }

    fn max_scroll(&self) -> f64 { (self.content_h - self.view_h()).max(0.0) }

    /// Lays the card out for its current content and returns the card height, capped at `max_h`.
    pub fn layout(&mut self, flow: &CardFlow, thread: &Thread, p: &'static Palette, max_h: f64) -> f64 {
        let finished = shows_thumbs(flow.text_done, flow.thinking, flow.label.is_some(), flow.has_reply());
        let key = (flow.generation, thread.serial, thread.turns.len(), p as *const Palette as usize, thread.rating_rev * 2 + finished as u64 + (thread.rules.rev << 40));
        if self.built == Some(key) { return self.fit(max_h); }
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        let built = self.bubbles.build(&Self::blocks(flow, thread), p, self.scale);
        (self.content_h, self.tab_rect) = (built.content_h, built.tab);
        self.built = Some(key);
        CATransaction::commit();
        self.fit(max_h)
    }

    /// Fades the content under the top edge unless scrolled to the top, and under the bottom
    /// edge unless scrolled to the end. Both are part of the viewport's mask, and the mask
    /// ends fully clear, so the screen behind shows through the fade.
    fn set_fade(&mut self, top: bool, bottom: bool, h: f64) {
        let key = (top, bottom, h.round() as i64);
        if self.fade_key == Some(key) { return; }
        self.fade_key = Some(key);
        let stops = fade_stops(top, bottom, h);
        let colors = stops.map(|(_, strength)| cg(Gray { level: 0.0, alpha: strength }));
        let objects: Vec<&AnyObject> = colors.iter().map(|c| unsafe { &*(CFRetained::as_ptr(c).as_ptr() as *const AnyObject) }).collect();
        let places = stops.map(|(place, _)| NSNumber::new_f64(place));
        unsafe {
            self.fade.setColors(Some(&NSArray::from_slice(&objects)));
            self.fade.setLocations(Some(&NSArray::from_retained_slice(&places)));
        }
    }

    /// The card's own layer: its contents fade in while the bar grows out of the pill.
    pub fn contents_layer(&self) -> &CALayer { &self.card }

    /// Updates the visible card. `card_x`, `card_y` are the card's top-left in window
    /// coordinates. The grow out of the pill is played by `rest_pill::grow_layers`.
    pub fn render(&mut self, flow: &CardFlow, thread: &Thread, p: &'static Palette, card_x: f64, card_y: f64, now: f64) {
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        (self.card_x, self.card_y) = (card_x, card_y);
        let entering = self.card.isHidden();
        self.card.setHidden(false);
        self.set_page(thread.menu.page_reach().0, thread.menu.drawn_w());
        // The card clips its parts, so it reaches over the wide page; its parts keep their own places.
        let ((l, r), h) = (self.card_span(), self.card_h);
        self.card.setBounds(rect(-l, 0.0, CARD_W + l + r, h));
        self.card.setPosition(objc2_core_foundation::CGPoint::new(card_x - l + (CARD_W + l + r) / 2.0, card_y + h / 2.0));
        let view_h = self.view_h();
        self.viewport.setFrame(rect(0.0, TOP_MARGIN, CARD_W, view_h));
        self.fade.setFrame(rect(0.0, 0.0, CARD_W, view_h));
        let body = flow.body();
        let ink = if flow.label.is_some() { p.muted } else { p.ink };
        if let Some(bottom) = self.bubbles.show_body(&body, ink, body_opacity(flow.thinking, now)) { self.live_bottom = bottom; }
        if thread.serial != self.seen_serial { self.seen_serial = thread.serial;
            self.glide.follow(); }
        let max = self.max_scroll();
        if self.glide.following {
            self.glide.aim(follow_target(self.bubbles.live_top, self.live_bottom, view_h, FOLLOW_ROOM, max), now);
            self.scroll = self.glide.at(now);
        }
        self.scroll = self.scroll.clamp(0.0, max);
        if let Some(t) = self.trace.as_mut().filter(|t| t.len() < 400) { t.push((now, self.scroll)); }
        self.set_fade(self.scroll > 0.5, self.scroll < max - 0.5, view_h);
        self.content.setFrame(rect(0.0, -self.scroll, CARD_W, self.content_h));
        CATransaction::commit();
        CATransaction::begin();
        CATransaction::setDisableActions(entering);
        CATransaction::setAnimationDuration(0.3);
        self.card.setOpacity(if flow.fading { 0.0 } else { 1.0 });
        CATransaction::commit();
    }

    /// Draws the always-on composer and optional quick-reply chips along the card's bottom edge.
    pub fn render_footer(&mut self, state: &FooterState, menu: &CornerMenu, p: &'static Palette, has_text: bool, now: f64) {
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        self.chips_h = if state.count() > 0 { CHIPS_H } else { 0.0 };
        self.footer.render(state, p, self.card_h - self.footer_h, CARD_W, has_text, now);
        // The backing is as wide as the page drawn on it, from the page's own left edge.
        self.footer.span_box(crate::corner_column::SIDE - menu.page_reach().0, menu.drawn_w());
        let bar_y = self.card_h - self.footer_h + self.chips_h;
        self.strip.render(menu, p, bar_y);
        self.strip.render_shade(menu.hold.shade(now), menu.hold.leg(now), p, bar_y, self.card_h - bar_y);
        CATransaction::commit();
    }

    /// The footer's place and words for a probe, with the card's top-left in window points.
    pub fn footer_report(&self, state: &FooterState) -> serde_json::Value {
        let mut out = self.footer.report(state, self.card_h - self.footer_h);
        out["card_h"] = serde_json::json!(self.card_h);
        out["footer_h"] = serde_json::json!(self.footer_h);
        out
    }

    pub fn take_trace(&mut self) -> Vec<(f64, f64)> { self.trace.as_mut().map(std::mem::take).unwrap_or_default() }

    /// True while the glide to the newest message still moves, so frames keep running.
    pub fn gliding(&self, now: f64) -> bool { self.glide.following && self.glide.active(now) }

    /// Natural scrolling: a positive delta moves the content down, toward the top. A hand
    /// scroll stops the follow until the next turn begins.
    pub fn scroll_by(&mut self, dy: f64) -> bool {
        let next = (self.scroll - dy).clamp(0.0, self.max_scroll());
        let moved = next != self.scroll;
        self.scroll = next;
        if moved { self.glide.wheel(next); }
        moved
    }

    /// Content points to global points: the card's place in the window, the window, the scroll.
    fn to_global(&self, win: (f64, f64)) -> (f64, f64) { (win.0 + self.card_x, win.1 + self.card_y + TOP_MARGIN - self.scroll) }

    /// Debug pill only: turns the underlines on or off and rebuilds the thread.
    pub fn set_terms(&mut self, on: bool) { self.bubbles.hints.enabled = on; self.built = None; }

    /// The term report plus the thread's viewport in global points, so a probe needs no snapshot.
    pub fn terms_report(&self, win: (f64, f64)) -> serde_json::Value {
        let mut out = self.bubbles.hints.report(self.to_global(win));
        out["view"] = serde_json::json!([win.0 + self.card_x, win.1 + self.card_y + TOP_MARGIN, CARD_W, self.view_h()]);
        out
    }

    /// What a window-local point is over. A wide page also takes the points of its extra room.
    pub fn hit(&self, x: f64, y: f64, menu: &CornerMenu) -> CardHit {
        let (cx, cy) = (x - self.card_x, y - self.card_y);
        let (l, r) = self.card_span();
        if cx < -l || cy < 0.0 || cx >= CARD_W + r || cy >= self.card_h { return CardHit::Outside; }
        let inside = cx >= 0.0 && cx < CARD_W;
        if self.footer_h > 0.0 && cy >= self.card_h - self.footer_h {
            let fy = cy - (self.card_h - self.footer_h);
            let bar = (self.bar_x(cx), fy - self.chips_h);
            let settings = menu.lists.settings();
            let on = if settings { menu.lists.page_hit(bar.0, bar.1) } else { menu.lists.bar_hit(bar.0, bar.1) };
            return match on {
                Some(StripHit::Model) => CardHit::Model,
                Some(StripHit::Row(i)) => CardHit::Row(i),
                // On a page the empty top row starts the shutting hold; any other empty spot does nothing.
                Some(StripHit::Empty) if settings => if bar.1 < strip_sizes::STRIP_H { CardHit::Bar } else { CardHit::Page },
                Some(StripHit::Empty) => CardHit::Bar,
                None if inside => CardHit::Footer(cx, fy),
                None => CardHit::Outside,
            };
        }
        if !inside { return CardHit::Outside; }
        if menu.is_open() { return CardHit::Card; }
        let sy = cy - TOP_MARGIN + self.scroll;
        if let Some((qx, qy, qw, qh)) = self.tab_rect {
            if cy >= TOP_MARGIN && cx >= qx && cx < qx + qw && sy >= qy && sy < qy + qh { return CardHit::Query; }
        }
        if cy >= TOP_MARGIN { if let Some(h) = self.bubbles.inline.hit(cx, sy) { return CardHit::Inline(h); } }
        if cy >= TOP_MARGIN { if let Some(i) = self.bubbles.hints.term_at((cx, sy)) { return CardHit::Term(i); } }
        thumb_hit(&self.bubbles.thumbs.rows, cx, cy, TOP_MARGIN, self.scroll).map_or(CardHit::Card, |(i, up)| CardHit::Thumb(i, up))
    }

    /// The pointer moved to `(x, y)`: the rule card under it lights what the pointer is on and
    /// shows its tip. Outside the thread's viewport, or with the menu open, nothing is lit.
    pub fn hover_inline(&mut self, x: f64, y: f64, menu_open: bool) {
        let (cx, cy) = (x - self.card_x, y - self.card_y);
        let over = !menu_open && cx >= 0.0 && cx < CARD_W && cy >= TOP_MARGIN && cy < self.card_h - self.footer_h;
        let at = if over { (cx, cy - TOP_MARGIN + self.scroll) } else { (-1.0e6, -1.0e6) };
        self.bubbles.inline.hover(at.0, at.1);
    }

    /// What each reply drew (card or bubble, its icon and words), for the debug probe.
    pub fn drawn(&self) -> serde_json::Value { serde_json::json!(self.bubbles.drawn) }

    /// Tints the term under the cursor, or none.
    pub fn hot_term(&mut self, over: CardHit, p: &Palette) {
        self.bubbles.hints.set_hot(match over { CardHit::Term(i) => Some(i), _ => None }, p, self.scale);
    }

    /// The line a click on term `i` sends, unless it repeats a click just made.
    pub fn term_question(&mut self, i: usize, now_ms: f64) -> Option<String> { self.bubbles.hints.question(i, now_ms) }

    /// Lights the thumb under the cursor, or none.
    pub fn hot_thumb(&mut self, over: CardHit) {
        self.bubbles.thumbs.set_hot(match over { CardHit::Thumb(i, up) => Some((i, up)), _ => None });
    }

    /// The layer tree facts a probe reports.
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({ "bubbles": self.bubbles.count, "scroll": self.scroll, "content_h": self.content_h, "view_h": self.view_h(),
            "following": self.glide.following, "fade_top": self.scroll > 0.5, "fade_bottom": self.scroll < self.max_scroll() - 0.5,
            "shade": (!self.strip.shade.isHidden()).then(|| { let f = self.strip.shade.frame(); [f.size.width, f.size.height] }),
            "viewport": [0.0, TOP_MARGIN, CARD_W, self.view_h()], "thumbs": self.bubbles.thumbs.rows.iter().map(|r| r.0).collect::<Vec<_>>() })
    }
}
