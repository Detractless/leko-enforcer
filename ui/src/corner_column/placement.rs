//! Where the chat column sits: a bottom corner of the screen that holds the pill, never over
//! the pill and never taller than the room it has. Pure math in global points with the
//! origin at the top-left, so every rule runs in a fast test with no window.

use super::{Corner, COLUMN_W, PILL_GAP, SCREEN_EDGE, TALLEST};

/// A rectangle as (x, y, width, height).
pub type Rect = (f64, f64, f64, f64);

/// Clear window space kept around the column, so a part sliding in is not cut at the edge.
const MARGIN_X: f64 = 16.0;
const MARGIN_Y: f64 = 8.0;

fn inside(r: Rect, p: (f64, f64)) -> bool { p.0 >= r.0 && p.0 < r.0 + r.2 && p.1 >= r.1 && p.1 < r.1 + r.3 }

/// The column's left edge on the usable area of the pill's screen.
pub fn column_x(corner: Corner, usable: Rect) -> f64 {
    let x = match corner {
        Corner::BottomRight => usable.0 + usable.2 - SCREEN_EDGE - COLUMN_W,
        Corner::BottomLeft => usable.0 + SCREEN_EDGE,
    };
    x.clamp(usable.0, (usable.0 + usable.2 - COLUMN_W).max(usable.0))
}

/// The top and bottom the column may reach: 16 pt inside the usable area, less the pill's
/// share when the pill's left to right span overlaps the column's. A pill in the lower half
/// lifts the bottom to 8 pt above it; a pill in the upper half stops the top 8 pt below it.
pub fn room(corner: Corner, pill: Rect, usable: Rect) -> (f64, f64) {
    let x = column_x(corner, usable);
    let (mut top, mut bottom) = (usable.1 + SCREEN_EDGE, usable.1 + usable.3 - SCREEN_EDGE);
    if pill.0 < x + COLUMN_W && pill.0 + pill.2 > x {
        if pill.1 + pill.3 / 2.0 >= usable.1 + usable.3 / 2.0 {
            bottom = bottom.min(pill.1 - PILL_GAP);
        } else {
            top = top.max(pill.1 + pill.3 + PILL_GAP);
        }
    }
    (top, bottom.max(top))
}

/// The tallest the column may be for this pill and screen. The thread scrolls past it.
pub fn tallest(corner: Corner, pill: Rect, usable: Rect) -> f64 {
    let (top, bottom) = room(corner, pill, usable);
    (bottom - top).min(TALLEST)
}

/// The column for content `wanted_h` tall: it stands on the bottom of its room and grows upward.
pub fn column_rect(corner: Corner, pill: Rect, usable: Rect, wanted_h: f64) -> Rect {
    let (_, bottom) = room(corner, pill, usable);
    let h = wanted_h.min(tallest(corner, pill, usable)).max(0.0);
    (column_x(corner, usable), bottom - h, COLUMN_W, h)
}

/// The one window that holds the pill and the column. `pad` is the pill's own window; with
/// no column it is the answer. An edge the column sets lands on a whole point, and the pill's
/// own edges are kept as they are, so the pill never moves when the column comes or goes.
pub fn window(pad: Rect, column: Option<Rect>) -> Rect {
    let Some(c) = column else { return pad };
    let (l, t) = (pad.0.min((c.0 - MARGIN_X).floor()), pad.1.min((c.1 - MARGIN_Y).floor()));
    let (r, b) = ((pad.0 + pad.2).max((c.0 + c.2 + MARGIN_X).ceil()), (pad.1 + pad.3).max((c.1 + c.3 + MARGIN_Y).ceil()));
    (l, t, r - l, b - t)
}

/// Whether a click or scroll at `p` is taken: only on the pill or anywhere in the column's
/// rectangle, gaps between bubbles included. The rest of the window passes it through.
pub fn takes_point(pill: Rect, column: Option<Rect>, p: (f64, f64)) -> bool {
    inside(pill, p) || column.is_some_and(|c| inside(c, p))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::move_mode::panel_window;

    /// A 1440 x 900 screen less a 25 pt menu bar and a 70 pt Dock.
    const USABLE: Rect = (0.0, 25.0, 1440.0, 805.0);
    const BOTTOM: f64 = 25.0 + 805.0 - 16.0;
    /// The pill at its six anchors on that screen.
    const PILLS: [Rect; 6] = [
        (1350.0, 727.0, 74.0, 97.0), (16.0, 727.0, 74.0, 97.0), (683.0, 727.0, 74.0, 97.0),
        (1350.0, 70.0, 74.0, 97.0), (16.0, 70.0, 74.0, 97.0), (683.0, 70.0, 74.0, 97.0),
    ];
    const CORNERS: [Corner; 2] = [Corner::BottomRight, Corner::BottomLeft];

    fn apart(a: Rect, b: Rect) -> bool { a.0 + a.2 <= b.0 || b.0 + b.2 <= a.0 || a.1 + a.3 <= b.1 || b.1 + b.3 <= a.1 }

    fn within(inner: Rect, outer: Rect) -> bool {
        inner.0 >= outer.0 && inner.1 >= outer.1 && inner.0 + inner.2 <= outer.0 + outer.2 && inner.1 + inner.3 <= outer.1 + outer.3
    }

    #[test]
    fn the_column_sits_sixteen_points_from_the_bottom_right_corner_and_grows_upward() {
        let pill = PILLS[2];
        let short = column_rect(Corner::BottomRight, pill, USABLE, 200.0);
        assert_eq!(short, (1052.0, BOTTOM - 200.0, 372.0, 200.0));
        assert_eq!(short.0 + short.2, USABLE.0 + USABLE.2 - 16.0, "16 from the right edge");
        assert_eq!(short.1 + short.3, USABLE.1 + USABLE.3 - 16.0, "16 above the bottom of the usable area");
        let taller = column_rect(Corner::BottomRight, pill, USABLE, 300.0);
        assert_eq!((taller.1, taller.1 + taller.3), (BOTTOM - 300.0, BOTTOM), "it grows upward on a fixed bottom");
        let most = column_rect(Corner::BottomRight, pill, USABLE, 2000.0);
        assert_eq!((most.2, most.3, most.1 + most.3), (372.0, 640.0, BOTTOM), "never wider than 372 or taller than 640");
        assert_eq!(column_rect(Corner::BottomRight, pill, USABLE, 0.0).3, 0.0, "only as tall as its content");
        let centred = pill.0 + pill.2 / 2.0 - 186.0;
        assert!((short.0 - centred).abs() > 300.0, "the column is in the corner, not centred on the pill");
    }

    #[test]
    fn the_left_corner_puts_the_column_sixteen_points_from_the_left_edge() {
        let pill = PILLS[2];
        let left = column_rect(Corner::BottomLeft, pill, USABLE, 200.0);
        assert_eq!(left, (16.0, BOTTOM - 200.0, 372.0, 200.0));
        let right = column_rect(Corner::BottomRight, pill, USABLE, 200.0);
        assert_eq!((left.1, left.2, left.3), (right.1, right.2, right.3), "only the side changes");
        // A Dock on the left: the usable area starts at x = 70 and the column follows it.
        let docked: Rect = (70.0, 25.0, 1370.0, 875.0);
        assert_eq!(column_rect(Corner::BottomLeft, pill, docked, 200.0).0, 86.0);
        assert!(within(column_rect(Corner::BottomLeft, pill, docked, 2000.0), docked));
    }

    #[test]
    fn the_column_never_covers_the_pill_and_keeps_eight_points_from_it() {
        // Low pill in the column's corner: the column's bottom is 8 pt above the pill.
        let low = column_rect(Corner::BottomRight, PILLS[0], USABLE, 300.0);
        assert_eq!(low.1 + low.3, PILLS[0].1 - 8.0);
        let low_left = column_rect(Corner::BottomLeft, PILLS[1], USABLE, 300.0);
        assert_eq!(low_left.1 + low_left.3, PILLS[1].1 - 8.0);
        // High pill: the column stays on the bottom and its top stops 8 pt under the pill.
        let short = column_rect(Corner::BottomRight, PILLS[3], USABLE, 300.0);
        assert_eq!(short.1 + short.3, BOTTOM);
        let long = column_rect(Corner::BottomRight, PILLS[3], USABLE, 2000.0);
        assert_eq!((long.1, long.1 + long.3), (PILLS[3].1 + PILLS[3].3 + 8.0, BOTTOM));
        // A pill whose span does not reach the column changes nothing, touching edges included.
        assert_eq!(column_rect(Corner::BottomRight, PILLS[2], USABLE, 2000.0).3, 640.0);
        let touching: Rect = (1052.0 - 74.0, 727.0, 74.0, 97.0);
        assert_eq!(column_rect(Corner::BottomRight, touching, USABLE, 300.0).1 + 300.0, BOTTOM);
        // Swept over the whole corner: the two never touch, whatever the thread's height.
        for corner in CORNERS {
            let x0 = column_x(corner, USABLE);
            for dx in [-73.0, -10.0, 0.0, 149.0, 298.0, 371.0] {
                for step in 0..=70 {
                    let pill: Rect = (x0 + dx, 31.0 + 10.0 * step as f64, 74.0, 97.0);
                    for wanted in [0.0, 60.0, 300.0, 640.0, 2000.0] {
                        let c = column_rect(corner, pill, USABLE, wanted);
                        assert!(apart(c, pill), "{corner:?} {pill:?} {c:?}");
                        if c.3 > 0.0 {
                            let gap = if c.1 >= pill.1 + pill.3 { c.1 - (pill.1 + pill.3) } else { pill.1 - (c.1 + c.3) };
                            assert!(gap >= 8.0, "{corner:?} {pill:?} {c:?} gap {gap}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_small_screen_shortens_the_column_and_keeps_all_of_it_on_screen() {
        // 600 pt tall with a menu bar: the room is the usable height less 16 at each end.
        let small: Rect = (0.0, 25.0, 1024.0, 575.0);
        let free: Rect = (475.0, 497.0, 74.0, 97.0);
        assert_eq!(tallest(Corner::BottomRight, free, small), 575.0 - 32.0);
        let c = column_rect(Corner::BottomRight, free, small, 2000.0);
        assert_eq!((c.1, c.3), (41.0, 543.0), "a long thread stops 16 under the menu bar and scrolls inside");
        // The pill's share comes off the room too.
        let cornered: Rect = (934.0, 497.0, 74.0, 97.0);
        assert_eq!(tallest(Corner::BottomRight, cornered, small), 497.0 - 8.0 - 41.0);
        // A Dock on the column's side, and a second screen that holds the pill.
        let screens: [Rect; 4] = [small, (0.0, 25.0, 1370.0, 875.0), (1440.0, 0.0, 1280.0, 720.0), (-1280.0, 200.0, 1280.0, 600.0)];
        for usable in screens {
            let room_box: Rect = (usable.0, usable.1 + 16.0, usable.2, usable.3 - 32.0);
            for corner in CORNERS {
                for (fx, fy) in [(0.5, 0.9), (0.99, 0.99), (0.01, 0.99), (0.99, 0.01), (0.01, 0.01), (0.9, 0.5)] {
                    let pill: Rect = (usable.0 + (usable.2 - 74.0) * fx, usable.1 + (usable.3 - 97.0) * fy, 74.0, 97.0);
                    for wanted in [60.0, 400.0, 640.0, 5000.0] {
                        let c = column_rect(corner, pill, usable, wanted);
                        assert!(within(c, room_box), "{usable:?} {corner:?} {pill:?} {c:?}");
                        assert!(c.3 <= tallest(corner, pill, usable) && c.3 <= 640.0);
                    }
                }
            }
        }
    }

    #[test]
    fn the_pill_keeps_its_exact_spot_while_the_column_opens_grows_and_closes() {
        // Closed, opening, growing (a half point too), at its tallest, shrinking, closed again.
        let life = [None, Some(96.0), Some(300.5), Some(640.0), Some(2000.0), Some(180.0), None];
        for corner in CORNERS {
            for slot in PILLS.into_iter().chain([(683.5, 727.5, 74.0, 97.0)]) {
                let pad = panel_window(slot);
                for wanted in life {
                    let column = wanted.map(|h| column_rect(corner, slot, USABLE, h));
                    let win = window(pad, column);
                    assert!(within(pad, win), "the pill's own window is inside the larger one");
                    // The pill is drawn at (slot - window) inside the window: that is its old spot, to the bit.
                    let local = (slot.0 - win.0, slot.1 - win.1);
                    assert_eq!((win.0 + local.0, win.1 + local.1), (slot.0, slot.1), "{corner:?} {slot:?} {wanted:?}");
                    match column {
                        None => assert_eq!(win, pad, "with no column the window is the pill's own"),
                        Some(c) => {
                            assert!(within(c, win) && apart(c, slot));
                            // An edge the column sets is on a whole point, so the pill's offset keeps the pill's own fraction.
                            for (edge, own) in [(win.0, pad.0), (win.1, pad.1), (win.0 + win.2, pad.0 + pad.2), (win.1 + win.3, pad.1 + pad.3)] {
                                assert!(edge == own || edge.fract() == 0.0, "{edge} {own}");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_click_outside_the_pill_and_the_column_passes_through_and_a_gap_between_bubbles_does_not() {
        for corner in CORNERS {
            let pill = PILLS[2];
            let column = column_rect(corner, pill, USABLE, 400.0);
            let win = window(panel_window(pill), Some(column));
            // Half way between the pill and the column: inside the larger window, taken by neither.
            let between = ((pill.0 + pill.2 / 2.0 + column.0 + column.2 / 2.0) / 2.0, pill.1 - 60.0);
            assert!(inside(win, between) && !inside(pill, between) && !inside(column, between));
            assert!(!takes_point(pill, Some(column), between), "the clear window passes the click through");
            for outside in [(win.0 + 2.0, win.1 + 2.0), (column.0 - 1.0, column.1 + 50.0), (column.0 + 100.0, column.1 - 1.0), (column.0 + 372.0, column.1 + 50.0), (column.0 + 100.0, column.1 + 400.0)] {
                assert!(!takes_point(pill, Some(column), outside), "{outside:?}");
            }
            // Anywhere in the column's rectangle is taken: its corners, its side space, a gap between bubbles.
            for dot in [(0.0, 0.0), (371.0, 399.0), (6.0, 200.0), (186.0, 123.0), (366.0, 20.0)] {
                assert!(takes_point(pill, Some(column), (column.0 + dot.0, column.1 + dot.1)), "{dot:?}");
            }
            assert!(takes_point(pill, Some(column), (pill.0 + 30.0, pill.1 + 40.0)), "the pill still takes its clicks");
            // With the column closed, the place it had passes everything through.
            assert!(!takes_point(pill, None, (column.0 + 186.0, column.1 + 123.0)));
        }
    }
}
