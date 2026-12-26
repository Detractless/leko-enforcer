//! The resting pill's fixed measures: one box and one logo for every state.

/// The pill's width and height in points: a box.
pub const PILL_W: f64 = 55.0;
pub const PILL_H: f64 = 55.0;
/// Soft corners.
pub const CORNER: f64 = 11.0;
/// The edge line's thickness.
pub const EDGE: f64 = 1.0;
/// The logo's side in points.
pub const LOGO_SIDE: f64 = 45.0;
/// How far the logo sits from the box's middle: to the right and down.
pub const LOGO_SHIFT: (f64, f64) = (-1.0, 1.0);

/// The pill's own rectangle with its top-left corner at `(x, y)`.
pub fn pill_at(x: f64, y: f64) -> (f64, f64, f64, f64) { (x, y, PILL_W, PILL_H) }

/// The logo's rectangle inside the pill: left, top, width, height.
pub fn logo_box() -> (f64, f64, f64, f64) {
    ((PILL_W - LOGO_SIDE) / 2.0 + LOGO_SHIFT.0, (PILL_H - LOGO_SIDE) / 2.0 + LOGO_SHIFT.1, LOGO_SIDE, LOGO_SIDE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_measures_are_one_box_with_soft_corners_and_a_logo() {
        assert_eq!((PILL_W, PILL_H, CORNER, EDGE, LOGO_SIDE, LOGO_SHIFT), (55.0, 55.0, 11.0, 1.0, 45.0, (-1.0, 1.0)));
        assert!(CORNER * 2.0 < PILL_H, "soft corners, not round ends");
        assert_eq!(pill_at(5.0, 6.0), (5.0, 6.0, 55.0, 55.0));
        assert_eq!(logo_box(), (4.0, 6.0, 45.0, 45.0), "1 pt left of the middle and 1 pt below it");
    }
}
