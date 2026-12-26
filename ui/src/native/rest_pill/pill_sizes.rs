//! The resting pill's fixed measures: one box and one mark (a closed eye with a slash across
//! each corner) for every state.

/// The pill's width and height in points: a box.
pub const PILL_W: f64 = 55.0;
pub const PILL_H: f64 = 55.0;
/// Soft corners.
pub const CORNER: f64 = 11.0;
/// The edge line's thickness.
pub const EDGE: f64 = 1.0;
/// The closed eye in the middle: its width from corner to corner and its lash line's thickness.
pub const EYE_W: f64 = 26.0;
pub const EYE_LINE: f64 = 2.5;
/// The slash across each corner: its length, its thickness, and how far its middle sits in from
/// the two sides that meet at that corner.
pub const SLASH_LEN: f64 = 9.0;
pub const SLASH_LINE: f64 = 2.5;
pub const SLASH_IN: f64 = 11.0;

/// The pill's own rectangle with its top-left corner at `(x, y)`.
pub fn pill_at(x: f64, y: f64) -> (f64, f64, f64, f64) { (x, y, PILL_W, PILL_H) }

/// The two ends of the slash in one corner; `sx` and `sy` are -1 for left and top, 1 for right
/// and bottom. It runs across the corner, so the four together stand around the eye.
pub fn slash_ends(sx: f64, sy: f64) -> [(f64, f64); 2] {
    let (mx, my) = (PILL_W / 2.0 + sx * (PILL_W / 2.0 - SLASH_IN), PILL_H / 2.0 + sy * (PILL_H / 2.0 - SLASH_IN));
    let d = SLASH_LEN / 2.0 / std::f64::consts::SQRT_2;
    [(mx - sx * d, my + sy * d), (mx + sx * d, my - sy * d)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_measures_are_one_box_with_soft_corners_an_eye_and_four_slashes() {
        assert_eq!((PILL_W, PILL_H, CORNER, EDGE), (55.0, 55.0, 11.0, 1.0));
        assert_eq!((EYE_W, EYE_LINE, SLASH_LEN, SLASH_LINE, SLASH_IN), (26.0, 2.5, 9.0, 2.5, 11.0));
        assert!(CORNER * 2.0 < PILL_H, "soft corners, not round ends");
        assert_eq!(pill_at(5.0, 6.0), (5.0, 6.0, 55.0, 55.0));
        // Each slash is 9 long with its middle 11 in from its corner, and leans across that corner:
        // the top two open upward like "/ \" and the bottom two mirror them.
        for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let [a, b] = slash_ends(sx, sy);
            assert!(((a.0 - b.0).hypot(a.1 - b.1) - 9.0).abs() < 1e-9, "9 long");
            let mid = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
            assert!((mid.0 - (27.5 + sx * 16.5)).abs() < 1e-9 && (mid.1 - (27.5 + sy * 16.5)).abs() < 1e-9, "11 in: {mid:?}");
            assert!(((a.0 - b.0) * sx * (a.1 - b.1) * sy) < 0.0, "across the corner, not at the middle");
        }
        let [a, b] = slash_ends(-1.0, -1.0);
        assert!(a.0 > b.0 && a.1 < b.1, "the top-left slash rises to the right: {a:?} {b:?}");
    }
}
