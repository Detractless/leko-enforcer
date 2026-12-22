//! The corner capsule and its menu as plain state and geometry, in card coordinates (the
//! card's top-left is 0, 0). The capsule is 53 x 24 pt, 6 pt from the top and right edges.

/// The column's width; a test below pins it to the one the layers use.
const CARD_W: f64 = crate::corner_column::COLUMN_W;

pub const CAP_W: f64 = 53.0;
pub const CAP_H: f64 = 24.0;
pub const CAP_X: f64 = CARD_W - 6.0 - CAP_W;
pub const CAP_Y: f64 = 6.0;
/// The scrolling area starts 2 pt under the capsule.
pub const STRIP_H: f64 = CAP_Y + CAP_H + 2.0;
pub const MENU_W: f64 = 150.0;
pub const ROW_H: f64 = 24.0;
pub const MENU_PAD: f64 = 4.0;
pub const MENU_X: f64 = CAP_X + CAP_W - MENU_W;
pub const MENU_Y: f64 = STRIP_H;
pub const MENU_H: f64 = ROW_H + MENU_PAD * 2.0;
/// The card is never shorter than this while the menu is open, so the row fits.
pub const MENU_CARD_MIN_H: f64 = 120.0;
/// How strong the capsule is drawn while the pointer is away from the column.
pub const REST_OPACITY: f32 = 0.6;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Hot { #[default] None, Menu, Close, Row(usize) }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CornerMenu {
    pub open: bool,
    pub muted: bool,
    pub hot: Hot,
    /// The pointer is somewhere inside the column, as the last redraw saw it.
    pub pointer_in: bool,
}

/// The capsule rests dimmed and is at full strength while the pointer is anywhere inside
/// the column or its menu is open. The redraw that already runs sets it: no timer.
pub fn capsule_opacity(pointer_in: bool, menu_open: bool) -> f32 {
    if pointer_in || menu_open { 1.0 } else { REST_OPACITY }
}

/// Which capsule half a card point is over: the dots on the left, the cross on the right.
pub fn capsule_half(cx: f64, cy: f64) -> Option<Hot> {
    if cx < CAP_X || cx >= CAP_X + CAP_W || cy < CAP_Y || cy >= CAP_Y + CAP_H { return None; }
    Some(if cx < CAP_X + (CAP_W - 1.0) / 2.0 + 0.5 { Hot::Menu } else { Hot::Close })
}

/// The menu row under a card point, if the menu is drawn there.
pub fn row_at(cx: f64, cy: f64) -> Option<usize> {
    let top = MENU_Y + MENU_PAD;
    if cx < MENU_X || cx >= MENU_X + MENU_W || cy < top || cy >= top + ROW_H { return None; }
    Some(0)
}

pub fn in_menu(cx: f64, cy: f64) -> bool { cx >= MENU_X && cx < MENU_X + MENU_W && cy >= MENU_Y && cy < MENU_Y + MENU_H }

impl CornerMenu {
    /// The one row as (label, dimmed).
    pub fn rows(&self) -> [(&'static str, bool); 1] {
        [(if self.muted { "Unmute voice" } else { "Mute voice" }, false)]
    }

    pub fn close(&mut self) { self.open = false; self.hot = Hot::None; }

    /// A conversation ended: the menu goes away but the mute choice stays.
    pub fn reset(&mut self) { self.close(); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "macos")]
    #[test]
    fn the_card_width_matches_the_layers() { assert_eq!(CARD_W, crate::native::card_layers::CARD_W); }

    #[test]
    fn the_capsule_sits_six_points_from_the_top_and_right() {
        assert_eq!((CAP_X + CAP_W, CAP_Y), (CARD_W - 6.0, 6.0));
        assert_eq!(capsule_half(CAP_X + 2.0, 10.0), Some(Hot::Menu));
        assert_eq!(capsule_half(CAP_X + CAP_W - 2.0, 10.0), Some(Hot::Close));
        assert_eq!(capsule_half(CAP_X - 1.0, 10.0), None);
    }

    #[test]
    fn the_menu_fits_a_card_one_hundred_twenty_points_tall() {
        assert!(MENU_Y + MENU_H <= MENU_CARD_MIN_H - 4.0);
        assert_eq!(row_at(MENU_X + 5.0, MENU_Y + MENU_PAD + ROW_H - 1.0), Some(0));
        assert_eq!(row_at(MENU_X + 5.0, MENU_Y + MENU_PAD + ROW_H + 1.0), None);
        assert_eq!(row_at(MENU_X - 1.0, MENU_Y + 10.0), None);
    }

    #[test]
    fn the_capsule_and_its_menu_fit_the_340_point_column() {
        assert_eq!(CARD_W, 340.0);
        // The capsule keeps its size, 6 pt from the column's top and right edges.
        assert_eq!((CAP_W, CAP_H), (53.0, 24.0));
        assert_eq!((CARD_W - (CAP_X + CAP_W), CAP_Y), (6.0, 6.0));
        assert!(CAP_X >= 0.0);
        // The menu opens fully inside the column, on one that is only 120 pt tall too.
        assert!(MENU_X >= 0.0 && MENU_X + MENU_W <= CARD_W, "menu spans {MENU_X}..{}", MENU_X + MENU_W);
        assert!(MENU_Y >= CAP_Y + CAP_H && MENU_Y + MENU_H <= MENU_CARD_MIN_H);
        // Its one row is whole: inside the menu on every side, and every corner of it is hit.
        let (left, top) = (MENU_X + MENU_PAD, MENU_Y + MENU_PAD);
        let (right, bottom) = (MENU_X + MENU_W - MENU_PAD, top + ROW_H);
        assert!(left >= MENU_X && right <= MENU_X + MENU_W && bottom <= MENU_Y + MENU_H);
        // The click area is the whole menu width, so it reaches past the lit row on both sides.
        for (x, y) in [(left, top), (right - 0.5, top), (left, bottom - 0.5), (right - 0.5, bottom - 0.5)] {
            assert_eq!(row_at(x, y), Some(0), "the row is cut at {x}, {y}");
            assert!(in_menu(x, y) && x < CARD_W && y < MENU_CARD_MIN_H);
        }
        // The label inside the row has room for the longest text at 12 pt.
        assert!(MENU_W - 2.0 * MENU_PAD - 20.0 >= 100.0);
    }

    #[test]
    fn the_one_row_reads_mute_voice_and_follows_the_settings() {
        let mut m = CornerMenu::default();
        assert_eq!(m.rows().map(|r| r.0), ["Mute voice"]);
        m.muted = true;
        assert_eq!(m.rows().map(|r| r.0), ["Unmute voice"]);
    }
}
