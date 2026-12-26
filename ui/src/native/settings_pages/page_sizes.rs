//! The Settings page's height, row places and click areas as plain numbers with no drawing,
//! all worked out from the one row list in `page_rows`. Every point is in bar coordinates: the
//! bar's top-left corner is 0, 0. The title sits in the top 32 pt, and the page has no typing line.

use super::browse_models::search_box::FIELD_H;
use super::page_rows::{Action, PageRow, ROWS};
use crate::corner_column::page_width::WIDE_W;
use crate::native::model_strip::strip_sizes::{name_width, Rect, StripHit, BAR_W, CLOSED_H, ICON_GAP, LIST_PAD, NAME_PT, ROWS_X, ROW_H, STRIP_H, TITLE_X};

/// The room a line takes between two rows, and the line itself, 4 pt down inside it.
pub const LINE_H: f64 = 9.0;
pub const LINE_PT: f64 = 1.0;
/// One quiet line of a model's page: 12 pt words in a 24 pt room.
pub const QUIET_H: f64 = 24.0;
const LINE_TOP: f64 = 4.0;
/// The room under the last part. Nothing is drawn in it, so the bar's lower edge stays whole.
pub const FOOT: f64 = 10.0;

/// The back arrow is this wide; every page's title word starts one gap and 2 pt after it.
pub const BACK_W: f64 = 6.0;
/// The back button reaches this far past the end of the title word.
pub const BACK_PAD: f64 = 8.0;

/// Where the title word starts on every page, so it does not move when the page changes.
pub fn title_x() -> f64 { TITLE_X + BACK_W + ICON_GAP + 2.0 }

/// A two-line model row, a line of a description, the pills' bar (room above them and their height).
pub const TALL_H: f64 = 46.0;
pub const TEXT_H: f64 = 17.0;
/// A row of side-by-side facts: a value over a small grey label.
pub const CELLS_H: f64 = 38.0;
pub const PILL_H: f64 = 25.0;
const BAR_PAD: f64 = 8.0;
/// A pill's side room, the gap between pills and the room at the bar's sides.
const PILL_PAD: f64 = 10.0;
const PILL_GAP: f64 = 6.0;
const SIDE: f64 = 12.0;
/// The words of a pill are this big (the width of a word is measured at the name size and scaled).
pub const PILL_PT: f64 = 12.0;

fn height_of(r: &PageRow) -> f64 {
    match r {
        PageRow::Item(Action::Field) => FIELD_H, PageRow::Item(_) => ROW_H, PageRow::Tall(_) => TALL_H, PageRow::Text(_) => TEXT_H, PageRow::Facts(_) => CELLS_H, PageRow::Line => LINE_H, PageRow::Quiet(_) => QUIET_H,
        PageRow::Button(_) | PageRow::Body(_) | PageRow::Fit(_) | PageRow::Foot => 0.0,
    }
}

/// The three places of a page: what stays above, what scrolls (its natural height, the height it
/// is shown in) and what stays below. `start..end` is the scrolling part in the row list.
struct Zones { head: f64, all: f64, view: f64, tail: f64, start: usize, end: usize, zoned: bool }

fn zones(rows: &[PageRow]) -> Zones {
    let sum = |s: &[PageRow]| s.iter().map(height_of).sum::<f64>();
    let Some(m) = rows.iter().position(|r| matches!(r, PageRow::Body(_) | PageRow::Fit(_))) else {
        let all = sum(rows);
        return Zones { head: 0.0, all, view: all - legacy_over(rows), tail: 0.0, start: 0, end: rows.len(), zoned: false };
    };
    let end = rows.iter().position(|r| *r == PageRow::Foot).filter(|f| *f > m).unwrap_or(rows.len());
    let all = sum(&rows[m + 1..end]);
    let view = match rows[m] { PageRow::Body(h) => h as f64, PageRow::Fit(h) => all.min(h as f64), _ => all };
    let bar = if rows[end..].iter().any(|r| matches!(r, PageRow::Button(_))) { BAR_PAD + PILL_H } else { 0.0 };
    Zones { head: sum(&rows[..m]), all, view, tail: sum(&rows[end..]) + bar, start: m + 1, end, zoned: true }
}

/// The top of every part of `rows`, with the part and its height, from just under the title. A
/// part under the scrolling place starts under the room it is shown in; pills sit in the bar.
fn parts_of(rows: &[PageRow]) -> Vec<(f64, f64, PageRow)> {
    let (z, top) = (zones(rows), STRIP_H + LIST_PAD);
    let mut y = top;
    rows.iter().enumerate().map(|(i, r)| {
        if z.zoned && i == z.end { y = top + z.head + z.view; }
        if matches!(r, PageRow::Button(_)) { return (y + BAR_PAD, PILL_H, *r); }
        let h = height_of(r);
        y += h;
        (y - h, h, *r)
    }).collect()
}

/// A page shows at most this many rows at once; more of them scroll inside the page.
pub const MAX_ROWS: usize = 8;

fn items_in(rows: &[PageRow]) -> usize { rows.iter().filter(|r| r.tap().is_some()).count() }

/// How much taller than 8 rows' worth a page with no zones is.
fn legacy_over(rows: &[PageRow]) -> f64 {
    let quiet = rows.iter().filter(|r| matches!(r, PageRow::Quiet(_))).count();
    ((rows.iter().filter(|r| matches!(r, PageRow::Item(_))).count()) as f64 * ROW_H + quiet as f64 * QUIET_H - MAX_ROWS as f64 * ROW_H).max(0.0)
}

/// The height of the room the rows are shown in: all of them, or 8 rows' worth (and every line)
/// when there are more; a page with zones adds what stays above and below its scrolling part.
pub fn view_h_of(rows: &[PageRow]) -> f64 { let z = zones(rows); z.head + z.view + z.tail }

/// How far the scrolling part can go up: nothing when it fits, the rest of its height beyond it.
pub fn max_offset(rows: &[PageRow]) -> f64 { let z = zones(rows); if z.zoned { (z.all - z.view).max(0.0) } else { legacy_over(rows) } }

/// The scrolling place: its top (bar coordinates) and the height it is shown in.
pub fn body_of(rows: &[PageRow]) -> (f64, f64) { let z = zones(rows); let top = STRIP_H + LIST_PAD; if z.zoned { (top + z.head, z.view) } else { (top, z.view) } }

/// True when row `i` of the list scrolls with the page.
pub fn scrolls(rows: &[PageRow], i: usize) -> bool { let z = zones(rows); i >= z.start && i < z.end }

/// The offset that brings tappable row `i` fully into view, starting from `offset`.
pub fn reveal(rows: &[PageRow], offset: f64, i: usize) -> f64 {
    let Some(r) = row_rect_of(rows, i) else { return offset };
    let at = tap_index(rows, i);
    if !scrolls(rows, at) { return offset; }
    let (body_top, view) = body_of(rows);
    let top = r.1 - body_top;
    let o = if top < offset { top } else if top + r.3 > offset + view { top + r.3 - view } else { offset };
    o.clamp(0.0, max_offset(rows))
}

/// The place in the row list of tappable row `i`.
fn tap_index(rows: &[PageRow], i: usize) -> usize { rows.iter().enumerate().filter(|(_, r)| r.tap().is_some()).nth(i).map_or(usize::MAX, |p| p.0) }

/// How wide the page of `rows` is. A page with a scrolling room of its own (`Body` or `Fit`) is
/// Browse or one model's page, the two wide ones; every other page is as wide as the bar.
pub fn width_of(rows: &[PageRow]) -> f64 {
    if rows.iter().any(|r| matches!(r, PageRow::Body(_) | PageRow::Fit(_))) { WIDE_W } else { BAR_W }
}

/// How wide a pill with `label` is: its words at pill size and a side room each side.
pub fn pill_w(label: &str) -> f64 { name_width(label) * PILL_PT / NAME_PT + 2.0 * PILL_PAD }

/// The "Add" pill of an add form's bar, inside the bar's row of width `row_w` (row coordinates):
/// the same pill as the model page's "Add", at the right end and in the middle of the row's height.
pub fn form_pill(row_w: f64) -> Rect {
    let w = pill_w(Action::Add.label());
    (row_w - w - (SIDE - ROWS_X), (ROW_H - PILL_H) / 2.0, w, PILL_H)
}

/// Each pill's left side and width, left to right: the last is at the right side, the rest at the left.
fn pills_of(rows: &[PageRow]) -> Vec<(f64, f64)> {
    let ws: Vec<f64> = rows.iter().filter_map(|r| if let PageRow::Button(a) = r { Some(pill_w(a.label())) } else { None }).collect();
    let (mut x, n, page_w) = (SIDE, ws.len(), width_of(rows));
    ws.iter().enumerate().map(|(i, w)| if i + 1 == n && n > 0 { (page_w - SIDE - w, *w) } else { let at = x; x += w + PILL_GAP; (at, *w) }).collect()
}

/// The widest the pills are together, gaps and sides included: it must fit the bar.
pub fn pills_w(rows: &[PageRow]) -> f64 { let p = pills_of(rows); p.iter().map(|x| x.1).sum::<f64>() + PILL_GAP * p.len().saturating_sub(1) as f64 + 2.0 * SIDE }

/// The page's height: the title row, 4 pt, each row, each line and the foot.
pub fn page_h_of(rows: &[PageRow]) -> f64 { STRIP_H + LIST_PAD + view_h_of(rows) + FOOT }

pub fn page_h() -> f64 { page_h_of(&ROWS) }

/// What the page adds to the closed bar's height.
pub fn page_extra() -> f64 { page_h() - CLOSED_H }

/// The click area of tappable row `i`: its own row, in full row width.
pub fn row_rect_of(rows: &[PageRow], i: usize) -> Option<Rect> {
    let p = parts_of(rows).into_iter().filter(|p| p.2.tap().is_some()).nth(i)?;
    if matches!(p.2, PageRow::Button(_)) {
        let k = rows.iter().take(tap_index(rows, i)).filter(|q| matches!(q, PageRow::Button(_))).count();
        let (x, w) = *pills_of(rows).get(k)?;
        return Some((x, p.0, w, p.1));
    }
    Some((ROWS_X, p.0, width_of(rows) - 2.0 * ROWS_X, p.1))
}

/// Every part with its place and whether it scrolls with the page (for the drawing).
pub fn placed_of(rows: &[PageRow]) -> Vec<(Rect, PageRow, bool)> {
    let z = zones(rows);
    let mut taps = 0;
    parts_of(rows).into_iter().enumerate().map(|(i, p)| {
        let r = if p.2.tap().is_some() { taps += 1; row_rect_of(rows, taps - 1).unwrap_or((ROWS_X, p.0, 0.0, p.1)) } else { (ROWS_X, p.0, width_of(rows) - 2.0 * ROWS_X, p.1) };
        (r, p.2, i >= z.start && i < z.end)
    }).collect()
}

pub fn row_rect(i: usize) -> Rect { row_rect_of(&ROWS, i).unwrap_or((ROWS_X, 0.0, 0.0, 0.0)) }

/// Where each line is drawn: 1 pt tall, as wide as the rows, with no click area.
pub fn line_rects_of(rows: &[PageRow]) -> Vec<Rect> {
    parts_of(rows).into_iter().filter(|p| p.2 == PageRow::Line).map(|p| (ROWS_X, p.0 + LINE_TOP, width_of(rows) - 2.0 * ROWS_X, LINE_PT)).collect()
}

pub fn line_rects() -> Vec<Rect> { line_rects_of(&ROWS) }

/// Where each quiet line of words sits: as wide as the rows, with no click area.
pub fn quiet_rects_of(rows: &[PageRow]) -> Vec<Rect> {
    parts_of(rows).into_iter().filter(|p| matches!(p.2, PageRow::Quiet(_))).map(|p| (ROWS_X, p.0, width_of(rows) - 2.0 * ROWS_X, p.1)).collect()
}

fn inside(r: Rect, x: f64, y: f64) -> bool { x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3 }

/// What a point on the bar is over while the page shows: a tappable row, or nothing (the title,
/// a line, the gaps). None when the point is beside or above the bar.
pub fn hit_of(rows: &[PageRow], x: f64, y: f64) -> Option<StripHit> { hit_at(rows, 0.0, x, y) }

/// The same with the rows scrolled up by `offset`: only the room the rows are shown in takes a tap.
pub fn hit_at(rows: &[PageRow], offset: f64, x: f64, y: f64) -> Option<StripHit> {
    if x < 0.0 || x >= width_of(rows) || y < 0.0 { return None; }
    let top = STRIP_H + LIST_PAD;
    if y < top || y >= top + view_h_of(rows) { return Some(StripHit::Empty); }
    let (body_top, body_h) = body_of(rows);
    let moved = |i: usize| scrolls(rows, tap_index(rows, i));
    let at = |i: usize| row_rect_of(rows, i).map(|r| if moved(i) { (r.0, r.1 - offset, r.2, r.3) } else { r });
    // A scrolling row only takes a tap inside the room it is shown in.
    let seen = |i: usize| !moved(i) || (y >= body_top && y < body_top + body_h);
    Some((0..items_in(rows)).find(|i| seen(*i) && at(*i).is_some_and(|r| inside(r, x, y))).map_or(StripHit::Empty, StripHit::Row))
}

pub fn hit(x: f64, y: f64) -> Option<StripHit> { hit_of(&ROWS, x, y) }

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::page_rows::{Action, PageRow::{Item, Line}};
    use crate::native::thread::corner_menu::CornerMenu;

    fn mid(r: Rect) -> (f64, f64) { (r.0 + r.2 / 2.0, r.1 + r.3 / 2.0) }

    #[test]
    fn the_page_height_and_every_click_area_come_from_the_one_row_list() {
        // 32 for the top row, 4, 32 for each of 4 rows, 9 for the line and 10 at the foot.
        assert_eq!(page_h(), 32.0 + 4.0 + 4.0 * 32.0 + 9.0 + 10.0);
        assert_eq!((page_h(), page_extra(), FOOT), (183.0, 107.0, 10.0), "the card grows 107 pt over the 76 pt closed bar");
        let (mute, exit) = (row_rect(0), row_rect(3));
        assert_eq!((mute.1, mute.3, exit.1, exit.3), (36.0, 32.0, 141.0, 32.0), "each row is its own 32 pt row, the line's 9 pt between");
        assert_eq!(exit.1 + exit.3 + FOOT, page_h());
        assert_eq!(line_rects(), [(ROWS_X, 136.0, BAR_W - 2.0 * ROWS_X, 1.0)], "one 1 pt line, 4 pt into its room");
        // A click on each row's middle lands on that row; the line, the title and the gaps are empty.
        assert_eq!(hit(mid(mute).0, mid(mute).1), Some(StripHit::Row(0)));
        assert_eq!(hit(mid(exit).0, mid(exit).1), Some(StripHit::Row(3)));
        let line = line_rects()[0];
        for y in [line.1, 133.0, 140.0, STRIP_H - 1.0, 5.0, page_h() - 1.0] { assert_eq!(hit(100.0, y), Some(StripHit::Empty), "y {y}"); }
        assert_eq!((hit(100.0, 35.9), hit(100.0, 36.0), hit(100.0, 131.9), hit(100.0, 132.0)), (Some(StripHit::Empty), Some(StripHit::Row(0)), Some(StripHit::Row(2)), Some(StripHit::Empty)));
        assert_eq!((hit(-1.0, 50.0), hit(BAR_W, 50.0), hit(50.0, -1.0)), (None, None, None));
        // Nothing is clickable at the top right where "Done" was.
        assert_eq!(hit(BAR_W - 20.0, 15.0), Some(StripHit::Empty));
        // The menu's own height is this page's extra, with no number of rows written anywhere else.
        let mut m = CornerMenu::default();
        m.lists.toggle(crate::native::model_strip::strip_lists::Open::Menu);
        assert_eq!(m.top_h(), STRIP_H + page_extra());
        // A longer list moves every size with it: the sizes are not written as 2.
        let long = [Item(Action::Mute), Line, Item(Action::Exit), Item(Action::Mute), Line];
        assert_eq!(page_h_of(&long), 32.0 + 4.0 + 3.0 * 32.0 + 2.0 * 9.0 + 10.0);
        assert_eq!(row_rect_of(&long, 2).map(|r| r.1), Some(36.0 + 32.0 + 9.0 + 32.0));
        assert_eq!(row_rect_of(&long, 3), None);
        assert_eq!(line_rects_of(&long).len(), 2);
        assert_eq!(hit_of(&long, 50.0, 36.0 + 32.0 + 9.0 + 32.0 + 5.0), Some(StripHit::Row(2)));
    }

    #[test]
    fn a_page_of_nine_rows_stays_eight_rows_tall_and_scrolls_inside_the_bar() {
        let nine: Vec<PageRow> = (0..9).map(|i| Item(Action::Entry(i))).collect();
        let eight = &nine[..8];
        assert_eq!(page_h_of(&nine), page_h_of(eight), "a ninth row adds no height");
        assert_eq!(page_h_of(&nine), 32.0 + 4.0 + 8.0 * 32.0 + 10.0);
        assert_eq!((max_offset(&nine), max_offset(eight)), (32.0, 0.0));
        // At rest the ninth row is below the room and takes no tap; scrolled to the end it is in reach.
        let ninth = row_rect_of(&nine, 8).unwrap();
        assert_eq!(hit_at(&nine, 0.0, 100.0, ninth.1 + 5.0), Some(StripHit::Empty), "cut off below the room");
        assert_eq!(hit_at(&nine, 32.0, 100.0, ninth.1 - 32.0 + 5.0), Some(StripHit::Row(8)), "scrolled in, the ninth is tapped");
        assert_eq!(hit_at(&nine, 32.0, 100.0, 36.0 + 5.0), Some(StripHit::Row(1)), "the first has scrolled out and the second is at the top");
        assert_eq!(hit_at(&nine, 32.0, 100.0, 10.0), Some(StripHit::Empty), "the title row does not move");
        // The lit row stays in view: reaching down and up moves the offset by whole rows.
        assert_eq!(reveal(&nine, 0.0, 7), 0.0);
        assert_eq!(reveal(&nine, 0.0, 8), 32.0);
        assert_eq!(reveal(&nine, 32.0, 0), 0.0);
        assert_eq!(reveal(&nine, 32.0, 5), 32.0, "a row already in view leaves it alone");
        assert_eq!(reveal(&nine, 0.0, 40), 0.0, "no such row");
        // With lines among the rows the room is still 8 rows plus the lines.
        let mixed = [Item(Action::Entry(0)), Line, Item(Action::Entry(1)), Item(Action::Entry(2)), Item(Action::Entry(3)), Item(Action::Entry(4)), Item(Action::Entry(5)), Item(Action::Entry(6)), Item(Action::Entry(7)), Item(Action::Entry(8))];
        assert_eq!(page_h_of(&mixed), 32.0 + 4.0 + 8.0 * 32.0 + 9.0 + 10.0);
        assert_eq!(reveal(&mixed, 0.0, 8), 32.0);
        // Seven rows and fewer need no scroll.
        assert_eq!(max_offset(&nine[..3]), 0.0);
    }

    #[test]
    fn a_page_with_zones_keeps_its_head_and_its_pill_bar_still_and_scrolls_only_the_middle() {
        use PageRow::{Body, Button, Fit, Foot, Quiet, Tall, Text};
        // A fixed room of 230 pt: the box above it and the last line below it stay, the models scroll.
        let browse: Vec<PageRow> = [vec![Item(Action::Field), Body(230)], (0..9).map(|i| Tall(Action::Hit(i))).collect(), vec![Foot, Line, Quiet(1)]].concat();
        assert_eq!(body_of(&browse), (STRIP_H + LIST_PAD + FIELD_H, 230.0), "the box is 36 points high");
        assert_eq!(max_offset(&browse), 9.0 * TALL_H - 230.0);
        assert_eq!(page_h_of(&browse), STRIP_H + LIST_PAD + FIELD_H + 230.0 + LINE_H + QUIET_H + FOOT);
        let few = [&browse[..3], &browse[10..]].concat();
        assert_eq!((page_h_of(&few), max_offset(&few)), (page_h_of(&browse), 0.0), "a short list keeps the page's height");
        // The box takes taps wherever the models are scrolled to; a model scrolled out of the room takes none.
        assert_eq!(hit_at(&browse, 100.0, 50.0, STRIP_H + LIST_PAD + 5.0), Some(StripHit::Row(0)));
        let (top, _) = body_of(&browse);
        assert_eq!(hit_at(&browse, 0.0, 50.0, top + 5.0), Some(StripHit::Row(1)));
        assert_eq!(hit_at(&browse, TALL_H, 50.0, top + 5.0), Some(StripHit::Row(2)), "scrolled one model up");
        assert_eq!(hit_at(&browse, 0.0, 50.0, top + 230.0 + 1.0), Some(StripHit::Empty), "under the room");
        // A page that fits its facts is as tall as they are; a long one stops at its most and scrolls.
        let facts = |n: u8| [vec![Fit(100), Text(0)], (1..n).map(Quiet).collect(), vec![Foot, Button(Action::OpenPage), Button(Action::Add)]].concat();
        let (short, long) = (facts(2), facts(12));
        assert_eq!(body_of(&short).1, TEXT_H + QUIET_H);
        assert_eq!((body_of(&long).1, max_offset(&long)), (100.0, TEXT_H + 11.0 * QUIET_H - 100.0));
        assert_eq!(page_h_of(&short), STRIP_H + LIST_PAD + TEXT_H + QUIET_H + BAR_PAD + PILL_H + FOOT);
        // The pills stay under the room, the last at the right side and the first at the left, apart and inside the bar.
        let (a, b) = (row_rect_of(&short, 0).unwrap(), row_rect_of(&short, 1).unwrap());
        assert_eq!((a.0, a.1, a.3, b.0 + b.2), (SIDE, b.1, PILL_H, WIDE_W - SIDE), "a model's page is 420 wide");
        assert_eq!((width_of(&short), width_of(&browse), width_of(&[Item(Action::Field)])), (WIDE_W, WIDE_W, BAR_W), "only Browse and One are wide");
        assert!(a.0 + a.2 + PILL_GAP <= b.0 && a.1 > body_of(&short).0 + body_of(&short).1);
        let p = row_rect_of(&long, 0).unwrap();
        assert!(hit_at(&long, 60.0, p.0 + 3.0, p.1 + 3.0) == Some(StripHit::Row(0)), "a pill takes its tap at any scroll place");
        // The pills of an added model (three) and of a model that cannot be added (two, the longest words) fit the bar.
        for pills in [[Button(Action::OpenPage), Button(Action::Reveal), Button(Action::Remove)].to_vec(), [Button(Action::OpenPage), Button(Action::Note(5))].to_vec()] {
            assert!(pills_w(&pills) <= BAR_W, "{}", pills_w(&pills));
        }
    }
}
