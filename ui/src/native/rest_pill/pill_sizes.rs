//! The resting pill's fixed measures: one size and one word for every state.

/// The pill's width and height in points.
pub const PILL_W: f64 = 90.0;
pub const PILL_H: f64 = 36.0;
/// Round ends: half the height.
pub const CORNER: f64 = 18.0;
/// The edge line's thickness.
pub const EDGE: f64 = 1.0;
/// The word's size, and its weight (0.3 is semibold in AppKit's scale).
pub const WORD_PT: f64 = 18.0;
pub const WORD_WEIGHT: f64 = 0.3;
/// The least room between the word and either end of the pill.
pub const MIN_SIDE: f64 = 8.0;
/// The one word the pill carries.
pub const WORD: &str = "Leko";

/// The pill's own rectangle with its top-left corner at `(x, y)`.
pub fn pill_at(x: f64, y: f64) -> (f64, f64, f64, f64) { (x, y, PILL_W, PILL_H) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_measures_are_one_pill_with_round_ends() {
        assert_eq!((PILL_W, PILL_H, CORNER, EDGE, WORD_PT, MIN_SIDE, WORD), (90.0, 36.0, 18.0, 1.0, 18.0, 8.0, "Leko"));
        assert_eq!(CORNER * 2.0, PILL_H, "round ends are half the height");
        assert_eq!(pill_at(5.0, 6.0), (5.0, 6.0, 90.0, 36.0));
    }
}
