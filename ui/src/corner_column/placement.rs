//! The window and the click rules around the pill and the open bar. Where the bar stands is
//! `open_in_place`. Pure math in global points with the origin at the top-left, so every rule
//! runs in a fast test with no window.

/// A rectangle as (x, y, width, height).
pub type Rect = (f64, f64, f64, f64);

/// Clear window space kept around the bar, so a part sliding in is not cut at the edge.
const MARGIN_X: f64 = 16.0;
const MARGIN_Y: f64 = 8.0;

fn inside(r: Rect, p: (f64, f64)) -> bool { p.0 >= r.0 && p.0 < r.0 + r.2 && p.1 >= r.1 && p.1 < r.1 + r.3 }

/// The one window. At rest `pad` is the pill's own window and it is the answer. While the bar
/// is open the window is the bar and its margin only: the pill is not drawn then and takes no
/// click, so nothing of the window lies outside the bar. An edge it sets lands on a whole point.
pub fn window(pad: Rect, bar: Option<Rect>) -> Rect {
    let Some(c) = bar else { return pad };
    let (l, t) = ((c.0 - MARGIN_X).floor(), (c.1 - MARGIN_Y).floor());
    let (r, b) = ((c.0 + c.2 + MARGIN_X).ceil(), (c.1 + c.3 + MARGIN_Y).ceil());
    (l, t, r - l, b - t)
}

/// Whether a click or scroll at `p` is taken: only the pill at rest, only the bar's rectangle
/// (gaps between bubbles included) while it is open. The rest of the window passes it through.
pub fn takes_point(pill: Rect, bar: Option<Rect>, p: (f64, f64)) -> bool {
    inside(bar.unwrap_or(pill), p)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corner_column::open_in_place::bar_rect;
    use crate::move_mode::panel_window;

    /// A 1440 x 900 screen less a 25 pt menu bar and a 70 pt Dock.
    const USABLE: Rect = (0.0, 25.0, 1440.0, 805.0);
    /// The pill at six spots on that screen.
    const PILLS: [Rect; 6] = [
        (1370.0, 800.0, 60.0, 24.0), (10.0, 800.0, 60.0, 24.0), (690.0, 800.0, 60.0, 24.0),
        (1370.0, 40.0, 60.0, 24.0), (10.0, 40.0, 60.0, 24.0), (690.0, 40.0, 60.0, 24.0),
    ];

    fn within(inner: Rect, outer: Rect) -> bool {
        inner.0 >= outer.0 && inner.1 >= outer.1 && inner.0 + inner.2 <= outer.0 + outer.2 && inner.1 + inner.3 <= outer.1 + outer.3
    }

    #[test]
    fn the_window_is_the_pill_at_rest_and_only_the_bar_with_its_margin_while_open() {
        for pill in PILLS {
            let pad = panel_window(pill);
            assert_eq!(window(pad, None), pad, "at rest the window is the pill's own");
            let bar = bar_rect(pill, USABLE, 300.0);
            let win = window(pad, Some(bar));
            assert!(within(bar, win), "the window holds the bar");
            assert!(win.2 <= bar.2 + 2.0 * MARGIN_X + 1.0 && win.3 <= bar.3 + 2.0 * MARGIN_Y + 1.0, "and little else: {win:?}");
            for edge in [win.0, win.1, win.0 + win.2, win.1 + win.3] { assert_eq!(edge.fract(), 0.0, "whole points"); }
        }
    }

    #[test]
    fn the_pill_keeps_its_exact_spot_while_the_bar_opens_grows_and_closes() {
        // Closed, opening, growing (a half point too), at its tallest, shrinking, closed again.
        let life = [None, Some(76.0), Some(300.5), Some(640.0), Some(2000.0), Some(180.0), None];
        for slot in PILLS.into_iter().chain([(683.5, 727.5, 60.0, 24.0)]) {
            let pad = panel_window(slot);
            for wanted in life {
                let win = window(pad, wanted.map(|h| bar_rect(slot, USABLE, h)));
                // The pill is drawn at (slot - window) when the window is its own: that is its old spot, to the bit.
                if wanted.is_none() { assert_eq!((win.0 + (slot.0 - win.0), win.1 + (slot.1 - win.1)), (slot.0, slot.1), "{slot:?}"); }
                assert_eq!(wanted.is_none(), win == pad, "only the closed window is the pill's own {slot:?} {wanted:?}");
            }
        }
    }

    #[test]
    fn a_click_outside_the_pill_and_the_column_passes_through_and_a_gap_between_bubbles_does_not() {
        let pill = PILLS[2];
        // At rest only the pill takes a click.
        assert!(takes_point(pill, None, (pill.0 + 30.0, pill.1 + 12.0)));
        for out in [(pill.0 - 1.0, pill.1 + 5.0), (pill.0 + 60.0, pill.1 + 5.0), (pill.0 + 30.0, pill.1 - 1.0), (pill.0 + 30.0, pill.1 + 24.0)] {
            assert!(!takes_point(pill, None, out), "{out:?}");
        }
        let bar = bar_rect(pill, USABLE, 400.0);
        let win = window(panel_window(pill), Some(bar));
        // Inside the larger window but beside the bar's rectangle: the margin passes the click through.
        for outside in [(win.0 + 2.0, win.1 + 2.0), (bar.0 - 1.0, bar.1 + 50.0), (bar.0 + 100.0, bar.1 - 1.0), (bar.0 + 372.0, bar.1 + 50.0), (bar.0 + 100.0, bar.1 + 400.0)] {
            assert!(!takes_point(pill, Some(bar), outside), "{outside:?}");
        }
        // Anywhere in the bar's rectangle is taken: its corners, its side space, a gap between bubbles.
        for dot in [(0.0, 0.0), (371.0, 399.0), (6.0, 200.0), (186.0, 123.0), (366.0, 20.0)] {
            assert!(takes_point(pill, Some(bar), (bar.0 + dot.0, bar.1 + dot.1)), "{dot:?}");
        }
        // The pill takes no click while the bar is open, even where the bar leaves its spot bare.
        let far_bar = bar_rect((10.0, 400.0, 60.0, 24.0), USABLE, 200.0);
        assert!(!takes_point((1000.0, 600.0, 60.0, 24.0), Some(far_bar), (1030.0, 612.0)), "an unseen part of the window passes clicks through");
        // With the bar shut, the place it had passes everything through.
        assert!(!takes_point(pill, None, (bar.0 + 186.0, bar.1 + 123.0)));
        println!("a click outside the pill and the column passes through and a gap between bubbles does not: ok");
    }
}
