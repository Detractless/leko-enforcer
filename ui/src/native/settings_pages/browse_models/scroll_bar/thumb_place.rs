//! Where the Browse models list's scroll bar stands, as plain numbers with no drawing, in bar
//! coordinates (the bar's top-left corner is 0, 0). The bar shows only while the list holds more than
//! its room (five models); its length is the share of the list that shows, and its place follows the
//! list's offset. It stands in the page's right margin, beside the rows, so it covers no row's words.

use crate::corner_column::page_width::WIDE_W;
use crate::native::model_strip::strip_sizes::{Rect, ROWS_X};
use crate::native::settings_pages::page_rows::PageRow;
use crate::native::settings_pages::page_sizes::{body_of, max_offset};

/// The bar is this wide and at least this long.
pub const THUMB_W: f64 = 3.0;
pub const THUMB_MIN: f64 = 20.0;
/// Room kept free at the top and the bottom of the track.
const END_GAP: f64 = 2.0;
/// A press at or right of this x (inside the models' room) takes hold of the bar and opens no model.
/// The row arrow ends 8 points inside a row's right edge, so the strip leaves it alone.
pub const GRAB_X: f64 = WIDE_W - ROWS_X - 6.0;

/// The bar for one list offset: the thumb (x, y, w, h), the track it slides in as (top, height), and
/// the most the list can scroll.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bar { pub thumb: Rect, pub track: (f64, f64), pub max: f64 }

/// The bar of the page `rows` scrolled by `offset`; none when the list fits its room.
pub fn bar_of(rows: &[PageRow], offset: f64) -> Option<Bar> {
    let max = max_offset(rows);
    if max <= 0.0 { return None; }
    let (top, view) = body_of(rows);
    let (track_top, track_h) = (top + END_GAP, view - 2.0 * END_GAP);
    let len = (track_h * view / (view + max)).clamp(THUMB_MIN.min(track_h), track_h);
    let y = track_top + offset.clamp(0.0, max) / max * (track_h - len);
    Some(Bar { thumb: (WIDE_W - ROWS_X + 1.0, y, THUMB_W, len), track: (track_top, track_h), max })
}

/// True when bar point `(x, y)` is on the bar's grab strip: the right end of the models' room, while there is a bar.
pub fn grab_zone(rows: &[PageRow], x: f64, y: f64) -> bool {
    let (top, view) = body_of(rows);
    max_offset(rows) > 0.0 && x >= GRAB_X && x < WIDE_W && y >= top && y < top + view
}

/// The list offset when the pointer is at bar height `y` and holds the thumb `held` points below its top.
/// A pointer past either end gives the list's first or last place, never beyond.
pub fn offset_at(bar: &Bar, y: f64, held: f64) -> f64 {
    let room = bar.track.1 - bar.thumb.3;
    if room <= 0.0 { return 0.0; }
    ((y - held - bar.track.0) / room * bar.max).clamp(0.0, bar.max)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::model_strip::strip_lists::StripLists;
    use crate::native::model_strip::strip_sizes::StripHit;
    use crate::native::settings_pages::browse_models::browse_rows::{rows, BODY_H};
    use crate::native::settings_pages::browse_models::search_state::Browse;
    use crate::native::settings_pages::page_rows::Action;
    use crate::native::settings_pages::page_sizes::{row_rect_of, TALL_H};

    fn rows_of(n: usize) -> Vec<PageRow> {
        let mut b = Browse::open(0.0);
        b.fill_made_up(n);
        rows(&b)
    }

    fn browse_page(n: usize) -> StripLists {
        let mut lists = StripLists::default();
        lists.show_models_page();
        lists.open_browse(0.0);
        lists.browse.fill_made_up(n);
        lists
    }

    #[test]
    fn the_bar_shows_only_for_a_long_list_and_its_length_and_place_follow_the_list() {
        for n in [0, 1, 4, 5] { assert_eq!(bar_of(&rows_of(n), 0.0), None, "{n} models fit the room: no bar"); }
        assert_eq!(BODY_H as f64, 5.0 * TALL_H, "the room holds exactly five rows");
        let mut lengths = Vec::new();
        for n in [6usize, 7, 12, 20, 40] {
            let rows = rows_of(n);
            let (top, view) = body_of(&rows);
            let first = bar_of(&rows, 0.0).unwrap_or_else(|| panic!("{n} models: a bar shows"));
            // Its length is the share of the list that shows.
            let share = view / (n as f64 * TALL_H);
            assert!((first.thumb.3 / first.track.1 - share).abs() < 1e-9, "{n}: length {} of {} is the share {share}", first.thumb.3, first.track.1);
            // Its place follows the list: the top of the track at the top, the foot of the track at the end, the middle between.
            let last = bar_of(&rows, first.max).unwrap();
            let half = bar_of(&rows, first.max / 2.0).unwrap();
            assert_eq!(first.thumb.1, first.track.0, "{n}: at the top of the list the bar is at the top");
            assert!((last.thumb.1 + last.thumb.3 - (first.track.0 + first.track.1)).abs() < 1e-9, "{n}: at the end the bar is at the foot");
            assert!((half.thumb.1 + half.thumb.3 / 2.0 - (top + view / 2.0)).abs() < 1e-9, "{n}: halfway down the list is halfway down the room");
            assert_eq!((bar_of(&rows, -50.0), bar_of(&rows, first.max + 50.0)), (Some(first), Some(last)), "{n}: an offset past an end is cut to it");
            assert!(first.thumb.1 >= top && last.thumb.1 + last.thumb.3 <= top + view, "{n}: the bar stays inside the room");
            // It stands right of every row, inside the card, so it covers no row's words.
            let row = row_rect_of(&rows, 1).unwrap();
            assert!(first.thumb.0 >= row.0 + row.2 && first.thumb.0 + first.thumb.2 <= WIDE_W, "{n}: beside the rows, not over them");
            lengths.push(first.thumb.3);
        }
        assert!(lengths.windows(2).all(|w| w[0] > w[1]), "a longer list gives a shorter bar: {lengths:?}");
        // A list that failed or is still looking holds no models: no bar.
        let mut b = Browse::open(0.0);
        b.fill_made_up(30);
        b.phase = crate::native::settings_pages::browse_models::search_state::Phase::Offline;
        assert_eq!(bar_of(&rows(&b), 0.0), None);
        assert_eq!(browse_page(8).bar_now().map(|b| b.max), Some(8.0 * TALL_H - BODY_H as f64));
        assert_eq!(browse_page(5).bar_now(), None, "exactly five models: no bar");
    }

    #[test]
    fn a_drag_on_the_bar_moves_the_list_and_a_click_beside_it_opens_the_model() {
        let mut lists = browse_page(12);
        let (top, view) = body_of(&lists.page_rows());
        let (max, bar) = (lists.max_scroll(), lists.bar_now().unwrap());
        assert_eq!(max, 12.0 * TALL_H - BODY_H as f64);
        // A press on the strip opens no model; a press beside it still reaches the first model.
        let y = top + 20.0;
        assert_eq!(lists.page_hit(GRAB_X + 2.0, y), Some(StripHit::Empty), "the strip opens nothing");
        for x in [30.0, 200.0, GRAB_X - 1.0] {
            let Some(StripHit::Row(k)) = lists.page_hit(x, y) else { panic!("x {x}: a click beside the bar reaches a model") };
            assert_eq!(lists.page_action(k), Some(Action::Hit(0)), "x {x}: it opens the first model");
        }
        assert!(!lists.bar_grab(200.0, y) && lists.grab.is_none(), "a press beside the bar takes no hold");
        assert!(!lists.bar_drag(y + 80.0) && lists.scroll == 0.0, "a drag with no hold moves nothing");
        // A press on the thumb keeps the list where it is; the drag moves it by the share of the track.
        let (t, room) = (bar.thumb, bar.track.1 - bar.thumb.3);
        let mid = t.1 + t.3 / 2.0;
        assert!(lists.bar_grab(GRAB_X + 2.0, mid) && lists.scroll == 0.0);
        assert!(lists.bar_drag(mid + room / 4.0));
        assert!((lists.scroll - max / 4.0).abs() < 1e-6, "a quarter of the track is a quarter of the list: {}", lists.scroll);
        assert!(lists.page_hit(GRAB_X + 2.0, y).is_some_and(|h| h == StripHit::Empty), "still no model under the strip while held");
        // Past the foot of the room the list stops at its last model; past the top it stops at its first.
        lists.bar_drag(mid + 1.0e6);
        assert_eq!(lists.scroll, max, "not past the last row");
        let last = row_rect_of(&lists.page_rows(), 12).unwrap();
        assert_eq!(last.1 + last.3 - lists.scroll, top + view, "the last model's foot is at the room's foot");
        lists.bar_drag(-1.0e6);
        assert_eq!(lists.scroll, 0.0, "not past the first row");
        // Let go: later moves change nothing. A press on the empty track centers the thumb there.
        lists.bar_release();
        assert!(!lists.bar_drag(mid + 90.0) && lists.scroll == 0.0 && lists.grab.is_none());
        assert!(lists.bar_grab(GRAB_X + 2.0, top + view / 2.0));
        assert!((lists.scroll - max / 2.0).abs() < 1e-6, "a press halfway down the track puts the list halfway");
        lists.bar_release();
        // With five models there is no strip: the same press reaches the model.
        let mut five = browse_page(5);
        assert!(!five.bar_grab(GRAB_X + 2.0, y) && five.page_hit(GRAB_X + 2.0, y) == Some(StripHit::Row(1)));
    }
}
