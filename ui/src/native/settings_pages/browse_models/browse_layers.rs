//! Draws the Browse models page with Core Animation layers: the back arrow and the bold title, the
//! search box, a quiet line that says what the list is, one row per model (its name, its maker in
//! gray after it, its size at the right and a row arrow) or a Try again row, and a last quiet line.
//! The rows sit in a clipped room at most 8 rows tall and move inside it as the page scrolls; the
//! title does not move. The parts are built when the page opens and dropped when it shuts.

use super::browse_rows::{field_text, quiet};
use super::scroll_bar::thumb_place::{bar_of, THUMB_W};
use crate::corner_column::page_width::WIDE_W;
use crate::native::model_strip::strip_layers::DIM_OPACITY;
use crate::native::model_strip::strip_lists::StripLists;
use crate::native::model_strip::strip_sizes::*;
use crate::native::palette::Palette;
use crate::native::pill_layers::{as_path, cg, line_text, lines as lines_path, named, rect, round_stroke, rounded_path, set_text, shape};
use crate::native::settings_pages::model_layers::count;
use crate::native::settings_pages::model_rows::fit_name;
use crate::native::settings_pages::page_rows::{Action, PageRow};
use crate::native::settings_pages::page_sizes::{body_of, max_offset, placed_of, row_rect_of, title_x};
use crate::native::settings_pages::state_icons::{set_glyph, Glyph};
use crate::native::thread::column_parts::part_backing::{backing, lit_backing, Part};
use crate::native::thread::corner_menu::{CornerMenu, Hot};
use objc2::rc::Retained;
use objc2_app_kit::NSFont;
use objc2_quartz_core::{kCAAlignmentRight, CALayer, CAShapeLayer, CATextLayer};

/// The layer name of the scroll bar, so a probe can find it in the window's layers.
pub const THUMB_NAME: &str = "browse-scroll-bar";

/// The most room the size words at the right of a row take.
const SIZE_ROOM: f64 = 84.0;

/// A tappable row: its group, backing, row arrow, the magnifier of the box, its words and its place.
struct Item { group: Retained<CALayer>, bg: Retained<CAShapeLayer>, arrow: Option<Retained<CAShapeLayer>>, marks: Vec<Retained<CAShapeLayer>>, labels: Vec<Retained<CATextLayer>>, action: Action, number: usize, scrolls: bool, rule: Option<Retained<CALayer>> }

/// What the search row draws, for the tests and the debug pill: whether any box is drawn, how many
/// magnifier strokes, the words' size, the line under the words, and the row's own rectangle.
#[derive(Clone, Copy, Debug)]
pub struct SearchLook { pub box_drawn: bool, pub marks: usize, pub words_pt: f64, pub rule: Option<Rect>, pub row: Rect }

pub struct BrowseLayers {
    holder: Retained<CALayer>,
    title: Retained<CATextLayer>,
    back: Retained<CAShapeLayer>,
    /// What stays in place (the box, the lines at the end) and, clipped, what scrolls (the models).
    fixed: Retained<CALayer>,
    view: Retained<CALayer>,
    content: Retained<CALayer>,
    /// The thin scroll bar at the right edge; hidden while the list fits its room.
    thumb: Retained<CALayer>,
    items: Vec<Item>,
    /// Each quiet line with its place and whether it scrolls; each thin line the same.
    quiet: Vec<(Retained<CATextLayer>, Rect, bool)>,
    lines: Vec<(Retained<CALayer>, Rect, bool)>,
    /// What the parts were built from.
    key: String,
    rows: Vec<PageRow>,
    offset: f64,
    scale: f64,
}

impl BrowseLayers {
    /// Builds the fixed parts inside `parent`, the strip's group; the rows come with the first draw.
    pub fn new(parent: &CALayer, scale: f64) -> BrowseLayers {
        let holder = CALayer::new();
        named(&holder, "browse-models-page");
        parent.addSublayer(&holder);
        let title = line_text(&holder, &NSFont::systemFontOfSize_weight(NAME_PT, 0.4), scale, false);
        (set_text(&title, "Browse models"), title.setFrame(rect(title_x(), (STRIP_H - DIVIDER_H - 18.0) / 2.0, WIDE_W - title_x() - ROWS_X, 18.0)));
        let back = round_stroke(&holder, 1.5);
        let fixed = CALayer::new();
        holder.addSublayer(&fixed);
        let view = CALayer::new();
        view.setMasksToBounds(true);
        holder.addSublayer(&view);
        let content = CALayer::new();
        view.addSublayer(&content);
        let thumb = CALayer::new();
        named(&thumb, THUMB_NAME);
        thumb.setCornerRadius(THUMB_W / 2.0);
        thumb.setHidden(true);
        holder.addSublayer(&thumb);
        BrowseLayers { holder, title, back, fixed, view, content, thumb, items: Vec::new(), quiet: Vec::new(), lines: Vec::new(), key: String::new(), rows: Vec::new(), offset: 0.0, scale }
    }

    /// How many layers the page holds, its own holder included.
    pub fn part_count(&self) -> usize { count(&self.holder) }

    /// The scroll bar as drawn now: whether it is hidden, and its rectangle.
    pub fn bar_look(&self) -> (bool, Rect) {
        let f = self.thumb.frame();
        (self.thumb.isHidden(), (f.origin.x, f.origin.y, f.size.width, f.size.height))
    }

    /// What the search row draws now; none before the page was drawn.
    pub fn search_row_look(&self) -> Option<SearchLook> {
        let item = self.items.iter().find(|i| i.action == Action::Field)?;
        let (g, rule) = (item.group.frame(), item.rule.as_ref().map(|l| l.frame()));
        Some(SearchLook {
            box_drawn: item.bg.path().is_some() || item.bg.lineWidth() > 0.0 || item.bg.fillColor().is_some() || item.bg.strokeColor().is_some(),
            marks: item.marks.len(),
            words_pt: item.labels.first().map_or(0.0, |l| l.fontSize()),
            rule: rule.map(|f| (f.origin.x, f.origin.y, f.size.width, f.size.height)),
            row: (g.origin.x, g.origin.y, g.size.width, g.size.height),
        })
    }

    /// Takes the whole page off the strip.
    pub fn remove(&self) { self.holder.removeFromSuperlayer(); }

    /// A line of words at `x`, `y` inside `group`, 18 pt tall.
    fn label(&self, group: &CALayer, font: &NSFont, (x, y): (f64, f64), room: f64, text: &str) -> Retained<CATextLayer> {
        let label = line_text(group, font, self.scale, false);
        label.setFrame(rect(x, y, room.max(0.0), 18.0));
        set_text(&label, text);
        label
    }

    /// Builds the rows of `lists` anew, dropping the ones there were.
    fn build(&mut self, rows: &[PageRow], lists: &StripLists) {
        for parent in [&self.content, &self.fixed] {
            let old: Vec<_> = unsafe { parent.sublayers() }.map_or_else(Vec::new, |subs| subs.iter().collect());
            old.iter().for_each(|l| l.removeFromSuperlayer());
        }
        let (font, small) = (NSFont::systemFontOfSize_weight(NAME_PT, 0.0), NSFont::systemFontOfSize_weight(HINT_PT, 0.0));
        let browse = &lists.browse;
        let (mut number, mut quiet_at) = (0, 0);
        let (mut items, mut quiets, mut lines) = (Vec::new(), Vec::new(), Vec::new());
        for (r, row, scrolls) in placed_of(rows) {
            let parent = if scrolls { &self.content } else { &self.fixed };
            match row {
                PageRow::Line => {
                    let line = CALayer::new();
                    parent.addSublayer(&line);
                    lines.push((line, (r.0, r.1 + 4.0, r.2, 1.0), scrolls));
                }
                PageRow::Quiet(_) => {
                    let text = line_text(parent, &small, self.scale, false);
                    text.setFrame(rect(r.0 + BUTTON_PAD, r.1 + (r.3 - 16.0) / 2.0, r.2 - 2.0 * BUTTON_PAD, 16.0));
                    set_text(&text, &quiet(browse, quiet_at));
                    quiet_at += 1;
                    quiets.push((text, r, scrolls));
                }
                PageRow::Item(action) | PageRow::Tall(action) => {
                    let n = number;
                    number += 1;
                    let group = CALayer::new();
                    group.setFrame(rect(r.0, r.1, r.2, r.3));
                    parent.addSublayer(&group);
                    let bg = shape(&group);
                    // The search row has no box: no path, no fill and no outline, only its magnifier, words and a line.
                    if action != Action::Field { bg.setPath(Some(as_path(&rounded_path(0.0, 0.0, r.2, r.3, [ROW_CORNER; 4])))); }
                    bg.setLineWidth(0.0);
                    let room = r.2 - 2.0 * BUTTON_PAD;
                    let (mut labels, mut arrow, mut marks, mut rule) = (Vec::new(), None, Vec::new(), None);
                    let mid = (r.3 - 18.0) / 2.0;
                    match action {
                        Action::Field => {
                            let line = CALayer::new();
                            line.setFrame(rect(0.0, r.3 - 1.0, r.2, 1.0));
                            group.addSublayer(&line);
                            rule = Some(line);
                            // A magnifier at the left: a ring and a short tail.
                            let ring = round_stroke(&group, 1.2);
                            ring.setPath(Some(as_path(&rounded_path(BUTTON_PAD, r.3 / 2.0 - 5.5, 9.0, 9.0, [4.5; 4]))));
                            let tail = round_stroke(&group, 1.2);
                            tail.setPath(Some(as_path(&lines_path(&[&[(BUTTON_PAD + 8.0, r.3 / 2.0 + 2.5), (BUTTON_PAD + 12.0, r.3 / 2.0 + 6.5)]]))));
                            marks = vec![ring, tail];
                            labels.push(self.label(&group, &font, (BUTTON_PAD + 21.0, mid), room - 21.0, &field_text(browse)));
                        }
                        Action::Hit(i) => {
                            let Some(hit) = browse.hits.get(i) else { continue };
                            let arrow_w = Glyph::RowArrow.size().0;
                            let text_room = room - SIZE_ROOM - arrow_w - ICON_GAP;
                            labels.push(self.label(&group, &font, (BUTTON_PAD, 5.0), text_room, &fit_name(&hit.name, text_room)));
                            labels.push(self.label(&group, &small, (BUTTON_PAD, 23.0), text_room, &fit_name(&hit.by_line(), text_room)));
                            for (y, words) in [(5.0, hit.size_label()), (23.0, hit.date_label())] {
                                let right = self.label(&group, &small, (r.2 - BUTTON_PAD - arrow_w - ICON_GAP - SIZE_ROOM, y), SIZE_ROOM, &words);
                                right.setAlignmentMode(unsafe { kCAAlignmentRight });
                                labels.push(right);
                            }
                            arrow = Some(round_stroke(&group, 1.5));
                        }
                        _ => labels.push(self.label(&group, &font, (BUTTON_PAD, mid), room, action.label())),
                    }
                    items.push(Item { group, bg, arrow, marks, labels, action, number: n, scrolls, rule });
                }
                _ => {}
            }
        }
        (self.items, self.quiet, self.lines) = (items, quiets, lines);
        self.rows = rows.to_vec();
    }

    /// Draws the page down to `full` points from the bar's top. A page that is folding away
    /// (`shown` false) keeps the rows it had, fading as the bar's lower edge covers them.
    pub fn render(&mut self, menu: &CornerMenu, p: &Palette, full: f64, shown: bool) {
        let lists = &menu.lists;
        if shown {
            let rows = lists.page_rows();
            let key = format!("{:?}", (&rows, &lists.browse));
            if key != self.key { self.build(&rows, lists); self.key = key; }
            self.offset = lists.scroll.clamp(0.0, max_offset(&rows));
        }
        // The bar: only for a list longer than its room, and only while the page is shown.
        let bar = bar_of(&self.rows, self.offset).filter(|_| shown);
        self.thumb.setHidden(bar.is_none());
        if let Some(bar) = bar {
            self.thumb.setFrame(rect(bar.thumb.0, bar.thumb.1, bar.thumb.2, bar.thumb.3));
            self.thumb.setBackgroundColor(Some(&cg(p.muted)));
            self.thumb.setOpacity(0.55);
        }
        // The holder keeps the page's own width and the place it has at full width, so its parts stand
        // still while the width glides; the strip's group, which cuts at its edge, uncovers them.
        self.holder.setFrame(rect(menu.page_shift(WIDE_W), 0.0, WIDE_W, full));
        self.fixed.setFrame(rect(0.0, 0.0, WIDE_W, full));
        let (top, view_h) = body_of(&self.rows);
        self.view.setFrame(rect(0.0, top, WIDE_W, view_h));
        self.content.setFrame(rect(0.0, -top - self.offset, WIDE_W, top + view_h + self.offset));
        self.title.setHidden(!shown);
        self.back.setHidden(!shown);
        self.title.setForegroundColor(Some(&cg(p.ink)));
        set_glyph(&self.back, Glyph::Back, &cg(p.muted), TITLE_X, (STRIP_H - DIVIDER_H) / 2.0);
        // A scrolling part is drawn where its row sits less the offset; the rest stays where it is.
        let up = |scrolls: bool| if scrolls { self.offset } else { 0.0 };
        for item in &self.items {
            let r = row_rect_of(&self.rows, item.number).unwrap_or_default();
            let y = r.1 - up(item.scrolls);
            let dim = item.action.is_dim();
            // A row that leaves under the room's top edge fades as it goes, like one at the bottom edge.
            let under_top = if item.scrolls { edge_fade(y, r.3, top) } else { 1.0 };
            item.group.setOpacity(((full - y) / r.3.max(1.0)).clamp(0.0, 1.0) as f32 * under_top * if dim { DIM_OPACITY } else { 1.0 });
            let lit = shown && menu.hot == Hot::Row(item.number) && item.action != Action::Field;
            let field = item.action == Action::Field;
            let (fill, stroke) = (cg(if lit { lit_backing(Part::MessageBar, p) } else { backing(Part::MessageBar, p) }), cg(p.close_border));
            item.bg.setFillColor(if field { None } else { Some(&fill) });
            item.bg.setStrokeColor(if field { None } else { Some(&stroke) });
            if let Some(rule) = &item.rule { rule.setBackgroundColor(Some(&cg(p.close_border))); }
            let typed = item.action == Action::Field && !lists.browse.text.is_empty();
            for (i, label) in item.labels.iter().enumerate() {
                let muted = (item.action == Action::Field && !typed) || (matches!(item.action, Action::Hit(_)) && i > 0);
                label.setForegroundColor(Some(&cg(if muted { p.muted } else { p.ink })));
            }
            for mark in &item.marks { mark.setStrokeColor(Some(&cg(p.muted))); mark.setFillColor(None); }
            if let Some(arrow) = &item.arrow { set_glyph(arrow, Glyph::RowArrow, &cg(p.muted), r.2 - BUTTON_PAD - Glyph::RowArrow.size().0, r.3 / 2.0); }
        }
        for (text, q, scrolls) in &self.quiet {
            text.setOpacity(((full - (q.1 - up(*scrolls))) / q.3).clamp(0.0, 1.0) as f32);
            text.setForegroundColor(Some(&cg(p.muted)));
        }
        for (line, r, scrolls) in &self.lines {
            line.setFrame(rect(r.0, r.1, r.2, r.3));
            line.setOpacity(((full - (r.1 - up(*scrolls))) / 9.0).clamp(0.0, 1.0) as f32);
            line.setBackgroundColor(Some(&cg(p.close_border)));
        }
    }
}

/// How strongly a row of height `h` at `y` shows while it slides under the room's top edge at `top`:
/// 1 when all of it is below the edge, 0 when none is.
fn edge_fade(y: f64, h: f64, top: f64) -> f32 { ((y + h - top) / h.max(1.0)).clamp(0.0, 1.0) as f32 }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_fades_as_it_slides_under_the_top_edge() {
        assert_eq!(edge_fade(100.0, 46.0, 100.0), 1.0, "a row at the top edge shows in full");
        assert_eq!(edge_fade(160.0, 46.0, 100.0), 1.0, "a row lower down shows in full");
        assert_eq!(edge_fade(77.0, 46.0, 100.0), 0.5, "half a row under the edge shows at half strength");
        assert_eq!(edge_fade(40.0, 46.0, 100.0), 0.0, "a row all the way under the edge does not show");
    }
    use crate::native::model_strip::strip_lists::Page;
    use crate::native::palette::DARK;
    use crate::native::settings_pages::browse_models::search_state::Hit;

    #[test]
    fn the_browse_page_rebuilds_without_growing_and_keeps_its_rows_apart() {
        let mut menu = CornerMenu::default();
        menu.lists.toggle(crate::native::model_strip::strip_lists::Open::Menu);
        menu.lists.open_browse(0.0);
        assert_eq!(menu.lists.page, Page::Browse);
        let hit = |n: &str| Hit { repo: format!("a/{n}"), name: n.into(), maker: "A".into(), author: String::new(), size: "about 2 GB".into(), too_big: false, no_room: false, parts: false, gated: false, tested: false, since: String::new() };
        menu.lists.browse.phase = crate::native::settings_pages::browse_models::search_state::Phase::Ready;
        menu.lists.browse.hits = vec![hit("One"), hit("Two"), hit("A very long model name that cannot fit on one row at all")];
        let mut page = BrowseLayers::new(&CALayer::new(), 2.0);
        page.render(&menu, &DARK, 200.0, true);
        let first = page.part_count();
        for _ in 0..3 {
            menu.lists.browse.type_text("q", 1.0);
            page.render(&menu, &DARK, 200.0, true);
        }
        assert_eq!(page.part_count(), first, "a new box text builds the same parts");
        assert_eq!(page.items.len(), 1 + 3, "the box and one row for each model");
        let long = &page.items[3].labels;
        assert!(long[0].frame().size.width + long[2].frame().size.width < WIDE_W - 2.0 * ROWS_X, "a long name leaves the size its room in the wide page");
    }
}
