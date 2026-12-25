//! The Settings page's height, row places and click areas as plain numbers with no drawing,
//! all worked out from the one row list in `page_rows`. Every point is in bar coordinates: the
//! bar's top-left corner is 0, 0. The title sits in the top 32 pt, and the page has no typing line.

use super::page_rows::{PageRow, ROWS};
use crate::native::model_strip::strip_sizes::{Rect, StripHit, BAR_W, CLOSED_H, ICON_GAP, LIST_PAD, ROWS_X, ROW_H, STRIP_H, TITLE_X};

/// The room a line takes between two rows, and the line itself, 4 pt down inside it.
pub const LINE_H: f64 = 9.0;
pub const LINE_PT: f64 = 1.0;
/// One quiet line of the info page: 12 pt words in a 21 pt room.
pub const QUIET_H: f64 = 21.0;
const LINE_TOP: f64 = 4.0;
/// The room under the last part. Nothing is drawn in it, so the bar's lower edge stays whole.
pub const FOOT: f64 = 10.0;

/// The back arrow is this wide; every page's title word starts one gap and 2 pt after it.
pub const BACK_W: f64 = 6.0;
/// The back button reaches this far past the end of the title word.
pub const BACK_PAD: f64 = 8.0;

/// Where the title word starts on every page, so it does not move when the page changes.
pub fn title_x() -> f64 { TITLE_X + BACK_W + ICON_GAP + 2.0 }

/// The top of every part of `rows`, with the part and its height, from just under the title.
fn parts_of(rows: &[PageRow]) -> Vec<(f64, f64, PageRow)> {
    let mut y = STRIP_H + LIST_PAD;
    rows.iter().map(|r| {
        let h = match r { PageRow::Item(_) => ROW_H, PageRow::Line => LINE_H, PageRow::Quiet(_) => QUIET_H };
        y += h;
        (y - h, h, *r)
    }).collect()
}

/// A page shows at most this many rows at once; more of them scroll inside the page.
pub const MAX_ROWS: usize = 8;

fn items_in(rows: &[PageRow]) -> usize { rows.iter().filter(|r| matches!(r, PageRow::Item(_))).count() }

/// The height of the room the rows are shown in: all of them, or 8 rows (and every line) when
/// there are more.
pub fn view_h_of(rows: &[PageRow]) -> f64 {
    let all = parts_of(rows).last().map_or(0.0, |p| p.0 + p.1 - STRIP_H - LIST_PAD);
    all - items_in(rows).saturating_sub(MAX_ROWS) as f64 * ROW_H
}

/// How far the rows can scroll up: nothing up to 8 rows, one row's height for each more.
pub fn max_offset(rows: &[PageRow]) -> f64 { items_in(rows).saturating_sub(MAX_ROWS) as f64 * ROW_H }

/// The offset that brings tappable row `i` fully into view, starting from `offset`.
pub fn reveal(rows: &[PageRow], offset: f64, i: usize) -> f64 {
    let Some(r) = row_rect_of(rows, i) else { return offset };
    let (top, view) = (r.1 - STRIP_H - LIST_PAD, view_h_of(rows));
    let o = if top < offset { top } else if top + r.3 > offset + view { top + r.3 - view } else { offset };
    o.clamp(0.0, max_offset(rows))
}

/// The page's height: the title row, 4 pt, each row, each line and the foot.
pub fn page_h_of(rows: &[PageRow]) -> f64 { STRIP_H + LIST_PAD + view_h_of(rows) + FOOT }

pub fn page_h() -> f64 { page_h_of(&ROWS) }

/// What the page adds to the closed bar's height.
pub fn page_extra() -> f64 { page_h() - CLOSED_H }

/// The click area of tappable row `i`: its own row, in full row width.
pub fn row_rect_of(rows: &[PageRow], i: usize) -> Option<Rect> {
    let p = parts_of(rows).into_iter().filter(|p| matches!(p.2, PageRow::Item(_))).nth(i)?;
    Some((ROWS_X, p.0, BAR_W - 2.0 * ROWS_X, p.1))
}

pub fn row_rect(i: usize) -> Rect { row_rect_of(&ROWS, i).unwrap_or((ROWS_X, 0.0, 0.0, 0.0)) }

/// Where each line is drawn: 1 pt tall, as wide as the rows, with no click area.
pub fn line_rects_of(rows: &[PageRow]) -> Vec<Rect> {
    parts_of(rows).into_iter().filter(|p| p.2 == PageRow::Line).map(|p| (ROWS_X, p.0 + LINE_TOP, BAR_W - 2.0 * ROWS_X, LINE_PT)).collect()
}

pub fn line_rects() -> Vec<Rect> { line_rects_of(&ROWS) }

/// Where each quiet line of words sits: as wide as the rows, with no click area.
pub fn quiet_rects_of(rows: &[PageRow]) -> Vec<Rect> {
    parts_of(rows).into_iter().filter(|p| matches!(p.2, PageRow::Quiet(_))).map(|p| (ROWS_X, p.0, BAR_W - 2.0 * ROWS_X, p.1)).collect()
}

fn inside(r: Rect, x: f64, y: f64) -> bool { x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3 }

/// What a point on the bar is over while the page shows: a tappable row, or nothing (the title,
/// a line, the gaps). None when the point is beside or above the bar.
pub fn hit_of(rows: &[PageRow], x: f64, y: f64) -> Option<StripHit> { hit_at(rows, 0.0, x, y) }

/// The same with the rows scrolled up by `offset`: only the room the rows are shown in takes a tap.
pub fn hit_at(rows: &[PageRow], offset: f64, x: f64, y: f64) -> Option<StripHit> {
    if x < 0.0 || x >= BAR_W || y < 0.0 { return None; }
    let top = STRIP_H + LIST_PAD;
    if y < top || y >= top + view_h_of(rows) { return Some(StripHit::Empty); }
    let at = |i: usize| row_rect_of(rows, i).map(|r| (r.0, r.1 - offset, r.2, r.3));
    Some((0..items_in(rows)).find(|i| at(*i).is_some_and(|r| inside(r, x, y))).map_or(StripHit::Empty, StripHit::Row))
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
}
