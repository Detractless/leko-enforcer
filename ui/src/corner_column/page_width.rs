//! How wide each page of the open bar is. Browse and one model's page are wide (420 points); every
//! other page, the Models list too, keeps the column's own content width (348). The window keeps
//! the room of the widest page and the page is drawn inside it, growing to the left. Pure numbers.

use super::CONTENT_W;
use crate::native::model_strip::strip_lists::Page;

/// The width of every page but the two wide ones.
pub const NARROW_W: f64 = CONTENT_W;
/// The width of Browse and of one model's page.
pub const WIDE_W: f64 = 420.0;
/// How much farther left a wide page reaches than a narrow one.
pub const EXTRA_W: f64 = WIDE_W - NARROW_W;

/// The width of `page`.
pub fn of(page: Page) -> f64 {
    match page { Page::Browse | Page::One => WIDE_W, Page::Settings | Page::Models | Page::Add | Page::Form => NARROW_W }
}

/// The width drawn when the glide from `from` to `to` has run `eased` of its way (0 to 1). It
/// moves in whole points and lands on `to` exactly at the end, so a page ends at 420 or 348.
pub fn glide(from: f64, to: f64, eased: f64) -> f64 {
    if eased >= 1.0 { return to; }
    (from + (to - from) * eased.max(0.0)).round()
}

/// How far a page `drawn_w` wide reaches past the narrow page's left and right sides (both 0 or
/// more). It grows left by up to `EXTRA_W`, less `short_left`, the part of that room the screen's
/// left edge takes away (see `open_in_place::short_left`); what is left over goes to the right.
pub fn reach(drawn_w: f64, short_left: f64) -> (f64, f64) {
    let grow = (drawn_w - NARROW_W).clamp(0.0, EXTRA_W);
    let left = grow.min(EXTRA_W - short_left.clamp(0.0, EXTRA_W));
    (left, grow - left)
}

/// Where a page `own_w` wide sits inside the bar while the bar is drawn `drawn_w` wide: its left
/// side, counted from the bar's left. It is the place the page has once the glide ends, so the
/// page's parts stand still on the screen and only the bar's edge moves over them. 0 when the bar
/// is drawn at the page's own width; more than 0 for a narrow page in a wider bar, less for a wide
/// page in a narrower one (the bar cuts what is past its edge).
pub fn shift(drawn_w: f64, own_w: f64, short_left: f64) -> f64 { reach(drawn_w, short_left).0 - reach(own_w, short_left).0 }

/// The drawn width of the page while it eases toward the width the page wants, on the same
/// curve and clock as the height of the list, so the two arrive together.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WidthMotion { from: f64, to: f64, start: f64, at: f64 }

impl Default for WidthMotion {
    fn default() -> Self { WidthMotion { from: NARROW_W, to: NARROW_W, start: 0.0, at: NARROW_W } }
}

impl WidthMotion {
    /// The width drawn now.
    pub fn at(&self) -> f64 { self.at }

    /// True while the width still runs toward its end.
    pub fn moving(&self) -> bool { self.at != self.to }

    /// Steps to `now` for a page that wants `want`, over `ms`. A new want starts from where the
    /// width is drawn, so a turn in the middle of a glide does not jump.
    pub fn step(&mut self, now: f64, want: f64, ms: f64) {
        if want != self.to { *self = WidthMotion { from: self.at, to: want, start: now, at: self.at }; }
        let t = ((now - self.start) / ms).clamp(0.0, 1.0);
        self.at = glide(self.from, self.to, 1.0 - (1.0 - t).powi(3));
    }

    /// The width at once, with no glide (a conversation that ended).
    pub fn set(&mut self, w: f64) { *self = WidthMotion { from: w, to: w, start: 0.0, at: w }; }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_browse_and_the_model_page_are_wide() {
        let pages = [Page::Settings, Page::Models, Page::Add, Page::One, Page::Browse, Page::Form];
        for page in pages {
            let wide = matches!(page, Page::Browse | Page::One);
            assert_eq!(of(page), if wide { 420.0 } else { 348.0 }, "{page:?}");
        }
        assert_eq!((NARROW_W, WIDE_W, EXTRA_W), (348.0, 420.0, 72.0));
        assert_eq!(of(Page::Models), CONTENT_W, "the Models list is as wide as it always was");
        // The glide stays between the two widths and ends on the exact one in both directions.
        for (from, to) in [(NARROW_W, WIDE_W), (WIDE_W, NARROW_W)] {
            let steps: Vec<f64> = (0..=10).map(|i| glide(from, to, i as f64 / 10.0)).collect();
            assert_eq!((steps[0], steps[10]), (from, to));
            assert!(steps.iter().all(|w| *w >= NARROW_W && *w <= WIDE_W && w.fract() == 0.0), "{steps:?}");
        }
        assert_eq!(glide(348.0, 420.0, 1.7), 420.0, "past the end is the end");
    }

    #[test]
    fn a_wide_page_reaches_left_first_and_right_only_where_the_screen_takes_the_left() {
        assert_eq!((reach(348.0, 0.0), reach(348.0, 72.0)), ((0.0, 0.0), (0.0, 0.0)), "a narrow page reaches nowhere");
        assert_eq!(reach(420.0, 0.0), (72.0, 0.0), "all to the left");
        assert_eq!(reach(420.0, 30.0), (42.0, 30.0), "the screen's edge takes 30 of the 72 and the page moves right by them");
        assert_eq!(reach(420.0, 72.0), (0.0, 72.0));
        assert_eq!(reach(384.0, 0.0), (36.0, 0.0), "half way");
        assert_eq!(reach(600.0, -5.0), (72.0, 0.0), "never past the widest page");
    }

    #[test]
    fn a_page_keeps_one_place_on_the_screen_while_the_width_glides() {
        // The bar's left side on the screen, counted from the narrow page's left: it moves with the glide.
        let bar_left = |w: f64, short: f64| -reach(w, short).0;
        for short in [0.0, 30.0, 72.0] {
            for own in [NARROW_W, WIDE_W] {
                let end = bar_left(own, short);
                for step in 0..=72 {
                    let w = NARROW_W + step as f64;
                    let at = shift(w, own, short);
                    assert_eq!(bar_left(w, short) + at, end, "a page {own} wide in a bar {w} wide, {short} short at the left");
                    // A narrow page lies whole inside the bar; a wide page covers the whole bar.
                    if own == NARROW_W { assert!(at >= 0.0 && at + own <= w, "{w} {short}"); } else { assert!(at <= 0.0 && at + own >= w, "{w} {short}"); }
                }
                assert_eq!(shift(own, own, short), 0.0, "no shift once the glide has ended");
            }
        }
        assert_eq!((shift(420.0, 348.0, 0.0), shift(348.0, 420.0, 0.0), shift(384.0, 420.0, 0.0)), (72.0, -72.0, -36.0));
    }
}
