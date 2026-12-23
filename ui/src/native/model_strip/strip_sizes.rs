//! The model strip's sizes and click areas as plain numbers, with no drawing. Every point is
//! in bar coordinates: the bar's top-left corner is 0, 0, and the bar is as wide as the
//! column's content. The strip is the top 32 pt of the bar and its last point is a 1 pt divider.

use crate::corner_column::CONTENT_W;
use crate::native::footer::layout::COMPOSER_H;

pub type Rect = (f64, f64, f64, f64);

/// The bar's width: the column less its 12 pt on each side.
pub const BAR_W: f64 = CONTENT_W;
/// The strip, its closing divider included.
pub const STRIP_H: f64 = 32.0;
pub const DIVIDER_H: f64 = 1.0;
/// The typing line under the strip and under an open list.
pub const TYPING_H: f64 = COMPOSER_H;
/// The closed bar: the strip over the typing line.
pub const CLOSED_H: f64 = STRIP_H + TYPING_H;
/// One list row, and the space above and below the rows.
pub const ROW_H: f64 = 32.0;
pub const LIST_PAD: f64 = 4.0;
/// Rows sit this far inside the bar's sides.
pub const ROWS_X: f64 = 5.0;
/// The model button: 24 pt tall, 5 pt inside the bar, round-ended.
pub const BUTTON_H: f64 = 24.0;
pub const BUTTON_X: f64 = 5.0;
/// The ring a hold runs round the bar: its line width, and how many short lines draw each corner.
pub const RING_W: f64 = 2.0;
pub const RING_CORNER_STEPS: usize = 18;
/// Inside the model button: side padding, icon, gap, arrow.
pub const BUTTON_PAD: f64 = 8.0;
pub const ICON_W: f64 = 15.0;
pub const ICON_GAP: f64 = 6.0;
pub const ARROW_W: f64 = 8.0;
/// A name is at most this wide per letter at 14 pt, a hint at 12 pt: a safe over-estimate.
pub const NAME_CHAR_W: f64 = 8.2;
pub const HINT_CHAR_W: f64 = 6.4;

/// What a point on the strip or in an open list is over.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StripHit { Model, Row(usize), Empty }

/// The height an open list adds to the bar: its rows, 4 pt above and below them, and a divider.
pub fn list_extra(rows: usize) -> f64 { if rows == 0 { 0.0 } else { rows as f64 * ROW_H + 2.0 * LIST_PAD + DIVIDER_H } }

/// Everything above the typing line: the strip, and the open list's rows and divider.
pub fn top_height(open_rows: Option<usize>) -> f64 { STRIP_H + list_extra(open_rows.unwrap_or(0)) }

/// The bar's height: the part above the typing line, the typing line and the typed lines past the first.
pub fn bar_height(open_rows: Option<usize>, grow: f64) -> f64 { top_height(open_rows) + TYPING_H + grow }

fn button_y() -> f64 { (STRIP_H - DIVIDER_H - BUTTON_H) / 2.0 }

/// The ring's track round a bar `h` tall with corners of radius `radius`: points from the top
/// middle clockwise and back to it. The line's middle runs half its width inside the bar's
/// edge, so the whole line stays on the bar.
pub fn ring_track(h: f64, radius: f64) -> Vec<(f64, f64)> {
    let (inset, r) = (RING_W / 2.0, radius - RING_W / 2.0);
    let mut out = vec![(BAR_W / 2.0, inset)];
    // Each corner's centre and the angle its curve starts at, in quarter turns from "up".
    let centres = [(BAR_W - radius, radius), (BAR_W - radius, h - radius), (radius, h - radius), (radius, radius)];
    for (quarter, (cx, cy)) in centres.into_iter().enumerate() {
        for step in 0..=RING_CORNER_STEPS {
            let a = (quarter as f64 + step as f64 / RING_CORNER_STEPS as f64) * std::f64::consts::FRAC_PI_2;
            out.push((cx + r * a.sin(), cy - r * a.cos()));
        }
    }
    out.push((BAR_W / 2.0, inset));
    out
}

/// The text width a name is given inside the model button.
pub fn name_width(name: &str) -> f64 { (name.chars().count() as f64 * NAME_CHAR_W).ceil() }

pub fn button_rect(name: &str) -> Rect {
    let w = BUTTON_PAD + ICON_W + ICON_GAP + name_width(name) + ICON_GAP + ARROW_W + BUTTON_PAD;
    (BUTTON_X, button_y(), w, BUTTON_H)
}

/// Row `i` of an open list, in full row width.
pub fn row_rect(i: usize) -> Rect { (ROWS_X, STRIP_H + LIST_PAD + i as f64 * ROW_H, BAR_W - 2.0 * ROWS_X, ROW_H) }

/// The top of each 1 pt divider: the strip's own, and the one over the typing line when a list is open.
pub fn divider_ys(open_rows: Option<usize>) -> Vec<f64> {
    let mut ys = vec![STRIP_H - DIVIDER_H];
    if let Some(n) = open_rows.filter(|n| *n > 0) { ys.push(top_height(Some(n)) - DIVIDER_H); }
    ys
}

fn inside(r: Rect, x: f64, y: f64) -> bool { x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3 }

/// What the point is over, or none when it is under the strip and its list (the typing line).
pub fn hit(x: f64, y: f64, open_rows: Option<usize>, name: &str) -> Option<StripHit> {
    if x < 0.0 || x >= BAR_W || y < 0.0 || y >= top_height(open_rows) { return None; }
    if let Some(n) = open_rows {
        if let Some(i) = (0..n).find(|i| inside(row_rect(*i), x, y)) { return Some(StripHit::Row(i)); }
    }
    Some(if inside(button_rect(name), x, y) { StripHit::Model } else { StripHit::Empty })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::footer::layout::{card_height, composer_layout_top, text_grow, view_height, ComposerLayout, BTN_SIZE, MAX_LINES, ROW_H as TEXT_ROW_H};
    use crate::native::footer::mode::FooterState;
    use crate::native::thread::column_parts::part_backing::BAR_RADIUS;
    use crate::native::thread::corner_menu::TOP_MARGIN;

    const NAMES: [&str; 4] = ["Instant", "Claude", "Gemini", "Codex"];

    #[test]
    // The name keeps the first sizes (28 over 40): the model-strip contract names this test.
    fn the_closed_bar_is_a_28_point_strip_over_the_40_point_typing_line() {
        assert_eq!((STRIP_H, TYPING_H, CLOSED_H), (32.0, 44.0, 76.0));
        assert_eq!(BAR_RADIUS, 22.0);
        let lay = composer_layout_top(372.0, &[], 0.0, 0, top_height(None));
        // One solid box from x = 12 to x = 360, 76 pt tall; its bottom is the footer's bottom.
        assert_eq!(lay.box_rect, (12.0, 0.0, 348.0, 76.0));
        assert_eq!(BAR_W, lay.box_rect.2);
        let mut state = FooterState::default();
        state.top = top_height(None);
        assert_eq!(state.height(), 76.0, "the bar is the footer: its bottom edge is the column's");
        assert_eq!(lay.box_rect.1 + lay.box_rect.3, state.height());
        // The strip is the top 32 pt and its last point is the 1 pt divider; the typing line is under it.
        assert_eq!(divider_ys(None), vec![31.0]);
        assert_eq!(lay.input_rect.1, lay.box_rect.1 + STRIP_H, "the typing line starts under the strip");
        assert_eq!(lay.input_rect.3, TEXT_ROW_H);
        // The 30 pt microphone and send buttons sit in the middle of the typing line, 7 pt from the bottom edge.
        for b in [lay.mic_rect, lay.send_rect] {
            assert_eq!((b.2, b.3), (BTN_SIZE, BTN_SIZE));
            assert!(BTN_SIZE == 30.0 && b.1 == lay.box_rect.1 + STRIP_H + 7.0 && b.1 + b.3 == lay.box_rect.1 + lay.box_rect.3 - 7.0);
        }
    }

    #[test]
    fn the_model_button_fits_the_strip_and_the_rest_of_the_strip_holds_no_button() {
        for name in NAMES {
            let b = button_rect(name);
            assert_eq!((b.0, b.3), (5.0, 24.0), "{name}: starts 5 pt inside, 24 pt tall");
            assert!(b.1 >= 0.0 && b.1 + b.3 <= STRIP_H - DIVIDER_H);
            assert!(b.0 + b.2 <= BAR_W / 2.0, "{name} stays in the left half");
            // The name's text room is the button less its padding, icon and arrow.
            let room = b.2 - BUTTON_PAD * 2.0 - ICON_W - ARROW_W - ICON_GAP * 2.0;
            assert!(room >= name.chars().count() as f64 * 7.0, "{name} is cut off");
            // A click on each part lands on that part and nowhere else.
            let mid = |r: Rect| (r.0 + r.2 / 2.0, r.1 + r.3 / 2.0);
            assert_eq!(hit(mid(b).0, mid(b).1, None, name), Some(StripHit::Model));
            // Where the dots and the X were there is nothing to click: the strip is plain there.
            for x in [b.0 + b.2 + 20.0, BAR_W - 37.0, BAR_W - 15.0, BAR_W - 1.0] { assert_eq!(hit(x, 13.0, None, name), Some(StripHit::Empty), "{name} at {x}"); }
        }
        assert_eq!(hit(100.0, STRIP_H + 1.0, None, "Instant"), None, "under the strip is the typing line");
    }

    #[test]
    fn the_ring_runs_from_the_top_middle_clockwise_round_the_bar_and_stays_on_it() {
        for h in [CLOSED_H, bar_height(Some(2), 0.0), bar_height(Some(3), 72.0)] {
            let t = ring_track(h, BAR_RADIUS);
            assert_eq!((t[0], t[t.len() - 1]), ((174.0, 1.0), (174.0, 1.0)), "it starts and ends at the top middle");
            assert_eq!(t.len(), 2 + 4 * (RING_CORNER_STEPS + 1));
            assert!(t[1].0 > 174.0 && t[1].1 == 1.0, "it sets off to the right, so it runs clockwise");
            // The line's middle is 1 pt inside the edge, so its 2 pt width never leaves the bar.
            assert!(t.iter().all(|p| p.0 >= 1.0 - 1e-9 && p.0 <= BAR_W - 1.0 + 1e-9 && p.1 >= 1.0 - 1e-9 && p.1 <= h - 1.0 + 1e-9), "{h}");
            // It reaches all four sides: right, bottom, left, then the top again.
            let side = |f: fn(&(f64, f64)) -> f64, want: f64| t.iter().position(|p| (f(p) - want).abs() < 1e-9);
            let (right, bottom, left) = (side(|p| p.0, BAR_W - 1.0), side(|p| p.1, h - 1.0), side(|p| p.0, 1.0));
            assert!(right.is_some() && right < bottom && bottom < left, "{right:?} {bottom:?} {left:?}");
            // Each corner follows the bar's own curve, 1 pt inside it, in steps too short to see.
            let (cx, cy) = (BAR_W - BAR_RADIUS, BAR_RADIUS);
            for p in &t[1..=RING_CORNER_STEPS + 1] { assert!(((p.0 - cx).hypot(p.1 - cy) - 21.0).abs() < 1e-9); }
            assert!(t.windows(2).skip(1).take(RING_CORNER_STEPS).all(|w| (w[0].0 - w[1].0).hypot(w[0].1 - w[1].1) < 2.0));
        }
    }

    #[test]
    fn typed_lines_still_grow_the_typing_line_up_to_five_under_the_strip() {
        let line_h = 18.0;
        for open in [None, Some(3)] {
            let mut last = 0.0;
            for lines in [1usize, 2, 3, 5, 9] {
                let grow = text_grow(lines, line_h);
                let lay = composer_layout_top(372.0, &[], grow, 0, top_height(open));
                let want = (lines.clamp(1, MAX_LINES) - 1) as f64 * line_h;
                assert_eq!(lay.input_rect.3, TEXT_ROW_H + want, "{lines} lines");
                assert_eq!(lay.box_rect.3, bar_height(open, grow), "{lines} lines grow the bar");
                assert_eq!(lay.input_rect.1, top_height(open), "the strip stays on top and keeps its size");
                assert!(lay.box_rect.3 >= last);
                last = lay.box_rect.3;
            }
            assert_eq!(last, bar_height(open, 4.0 * line_h), "past five lines the text scrolls inside");
        }
    }

    #[test]
    // Named for the first row height (30); a row is 32 now. The model-strip contract names this test.
    fn an_open_list_adds_thirty_points_a_row_plus_nine_and_the_typing_line_stays_put() {
        let bottom = |l: &ComposerLayout| l.box_rect.1 + l.box_rect.3;
        for rows in [1usize, 2, 3] {
            assert_eq!(list_extra(rows), 32.0 * rows as f64 + 9.0);
            let closed = composer_layout_top(372.0, &[], 0.0, 0, top_height(None));
            let open = composer_layout_top(372.0, &[], 0.0, 0, top_height(Some(rows)));
            assert_eq!(open.box_rect.3 - closed.box_rect.3, 32.0 * rows as f64 + 9.0);
            // The bar grows upward: its bottom edge, the typing line and the buttons do not move.
            assert_eq!(open.box_rect.1, closed.box_rect.1, "the bar's top is the footer's top");
            assert_eq!(bottom(&open) - open.input_rect.1, bottom(&closed) - closed.input_rect.1, "the typing line keeps its place against the bottom");
            assert_eq!(bottom(&open) - open.mic_rect.1, bottom(&closed) - closed.mic_rect.1);
            assert_eq!(bottom(&open) - open.send_rect.1, bottom(&closed) - closed.send_rect.1);
        }
        // Order from the top: strip, divider, rows, divider, typing line.
        let n = 3;
        assert_eq!(row_rect(0).1, STRIP_H + 4.0);
        assert_eq!(row_rect(n - 1).1 + ROW_H + 4.0, top_height(Some(n)) - DIVIDER_H);
        assert_eq!(divider_ys(Some(n)), vec![31.0, 32.0 + 4.0 + 96.0 + 4.0]);
        assert_eq!(top_height(Some(n)) + TYPING_H, CLOSED_H + 105.0);
        // A tap lands on its row, and not on the strip above or the typing line below.
        for i in 0..n { let r = row_rect(i); assert_eq!(hit(r.0 + 40.0, r.1 + 15.0, Some(n), "Claude"), Some(StripHit::Row(i))); }
        assert_eq!(hit(50.0, STRIP_H - 1.0, Some(n), "Claude"), Some(StripHit::Empty));
        assert_eq!(hit(50.0, top_height(Some(n)) + 1.0, Some(n), "Claude"), None);
    }

    #[test]
    fn the_column_stays_inside_its_room_with_a_list_open_and_the_thread_gives_up_height_first() {
        let tallest = bar_height(Some(3), text_grow(MAX_LINES, 18.0));
        assert!(tallest + 34.0 < 300.0, "the tallest bar with chips is {tallest} pt plus 34");
        for open in [None, Some(1), Some(3)] {
            for lines in [1usize, 5] {
                let footer = bar_height(open, text_grow(lines, 18.0));
                for room in [320.0_f64,400.0, 600.0, 640.0, 900.0] {
                    let max_h = room.min(640.0);
                    for content in [0.0, 80.0, 500.0, 50_000.0] {
                        let card = card_height(TOP_MARGIN, content, footer, max_h, 60.0);
                        assert!(card <= max_h, "{card} pt over a room of {max_h}");
                        assert!(card - footer >= TOP_MARGIN, "the bar is drawn whole under the top margin");
                        assert!(view_height(card, TOP_MARGIN, footer) >= 0.0);
                        if content > 640.0 { assert_eq!(card, max_h, "a long thread fills the room and scrolls inside"); }
                    }
                }
            }
        }
    }
}
