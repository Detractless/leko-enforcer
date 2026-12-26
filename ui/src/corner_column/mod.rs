//! The chat column's sizes, written once, and the corner it opens in. Drawing, placement and
//! the cards inside the thread all read these, so no part is laid out for another width.

pub mod open_in_place;
pub mod page_width;
pub mod placement;

/// The column's width.
pub const COLUMN_W: f64 = 372.0;
/// Clear space between the column's edge and its parts, on each side.
pub const SIDE: f64 = 12.0;
/// The width bubbles, tables, cards, chips and the message bar share.
pub const CONTENT_W: f64 = COLUMN_W - 2.0 * SIDE;
/// The column is never taller than this.
pub const TALLEST: f64 = 640.0;
/// Space between the column and the edges of the usable screen area.
pub const SCREEN_EDGE: f64 = 16.0;
/// Space kept between the column and the pill when the pill is in the way.
pub const PILL_GAP: f64 = 8.0;

/// The two values `threadCorner` may hold, default first.
pub const CORNER_NAMES: [&str; 2] = ["bottom-right", "bottom-left"];

/// The bottom corner of the screen the column opens in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Corner {
    #[default]
    BottomRight,
    BottomLeft,
}

impl Corner {
    /// Reads a saved value. Anything missing or unknown means bottom-right.
    pub fn parse(value: Option<&str>) -> Corner {
        match value {
            Some("bottom-left") => Corner::BottomLeft,
            _ => Corner::BottomRight,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Corner::BottomRight => CORNER_NAMES[0],
            Corner::BottomLeft => CORNER_NAMES[1],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_content_width_is_the_column_less_both_sides() {
        assert_eq!((COLUMN_W, SIDE, CONTENT_W), (372.0, 12.0, 348.0));
        assert_eq!((TALLEST, SCREEN_EDGE, PILL_GAP), (640.0, 16.0, 8.0));
    }

    #[test]
    fn only_bottom_left_reads_as_the_left_corner() {
        assert_eq!(Corner::parse(Some("bottom-left")), Corner::BottomLeft);
        for other in [None, Some("bottom-right"), Some("top-right"), Some(""), Some("Bottom-Left")] {
            assert_eq!(Corner::parse(other), Corner::BottomRight, "{other:?}");
        }
        for corner in [Corner::BottomRight, Corner::BottomLeft] {
            assert_eq!(Corner::parse(Some(corner.name())), corner);
        }
    }
}
