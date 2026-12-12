//! The corner capsule and its menu as plain state and geometry, in card coordinates (the
//! card's top-left is 0, 0). The capsule is 53 x 24 pt, 6 pt from the top and right edges.

/// The card's width; a test below pins it to the one the layers use.
const CARD_W: f64 = 600.0;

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
pub const MENU_H: f64 = ROW_H * 3.0 + MENU_PAD * 2.0;
/// The card is never shorter than this while the menu is open, so all three rows fit.
pub const MENU_CARD_MIN_H: f64 = 120.0;
pub const COPIED_MS: f64 = 900.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Hot { #[default] None, Menu, Close, Row(usize) }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CornerMenu {
    pub open: bool,
    pub muted: bool,
    pub copied_until: Option<f64>,
    pub hot: Hot,
}

/// Which capsule half a card point is over: the dots on the left, the cross on the right.
pub fn capsule_half(cx: f64, cy: f64) -> Option<Hot> {
    if cx < CAP_X || cx >= CAP_X + CAP_W || cy < CAP_Y || cy >= CAP_Y + CAP_H { return None; }
    Some(if cx < CAP_X + (CAP_W - 1.0) / 2.0 + 0.5 { Hot::Menu } else { Hot::Close })
}

/// The menu row under a card point, if the menu is drawn there.
pub fn row_at(cx: f64, cy: f64) -> Option<usize> {
    let top = MENU_Y + MENU_PAD;
    if cx < MENU_X || cx >= MENU_X + MENU_W || cy < top || cy >= top + ROW_H * 3.0 { return None; }
    Some(((cy - top) / ROW_H) as usize)
}

pub fn in_menu(cx: f64, cy: f64) -> bool { cx >= MENU_X && cx < MENU_X + MENU_W && cy >= MENU_Y && cy < MENU_Y + MENU_H }

impl CornerMenu {
    /// The three rows, in order, as (label, dimmed).
    pub fn rows(&self, has_reply: bool, now: f64) -> [(&'static str, bool); 3] {
        let copied = self.copied_until.is_some_and(|t| now < t);
        [
            (if self.muted { "Unmute voice" } else { "Mute voice" }, false),
            (if copied { "Copied" } else { "Copy last reply" }, !has_reply),
            ("Move pill", false),
        ]
    }

    pub fn close(&mut self) { self.open = false; self.copied_until = None; self.hot = Hot::None; }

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
        assert_eq!(row_at(MENU_X + 5.0, MENU_Y + MENU_PAD + ROW_H * 2.0 + 1.0), Some(2));
        assert_eq!(row_at(MENU_X - 1.0, MENU_Y + 10.0), None);
    }

    #[test]
    fn the_rows_read_in_order_and_follow_the_settings() {
        let mut m = CornerMenu::default();
        assert_eq!(m.rows(true, 0.0).map(|r| r.0), ["Mute voice", "Copy last reply", "Move pill"]);
        m.muted = true;
        m.copied_until = Some(900.0);
        assert_eq!(m.rows(false, 100.0).map(|r| r.0), ["Unmute voice", "Copied", "Move pill"]);
        assert!(m.rows(false, 100.0)[1].1);
    }
}
