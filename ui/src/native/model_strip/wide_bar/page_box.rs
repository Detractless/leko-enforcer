//! Where the bar stands in the card when Browse or one model's page makes it 420 wide: its left
//! edge moves out of the narrow column by the reach, its width is the drawn width, and the points
//! it takes are only those of that box. With a narrow page the reach is 0 and the width 348, which
//! is the bar as it always was.

use crate::corner_column::page_width::WIDE_W;
use crate::corner_column::placement::Rect;
use crate::corner_column::{open_in_place, SIDE};
use crate::native::card_layers::{CardLayers, CARD_W};
use crate::native::thread::corner_menu::CornerMenu;
use crate::native::footer::layout::CHIPS_H;
use crate::native::footer::mode::FooterState;

impl CardLayers {
    /// Takes the page's reach (how far it stands left of the narrow bar) and its drawn width.
    pub fn set_page(&mut self, left: f64, width: f64) { self.page = (left, width); }

    /// How far the card reaches past the narrow column to the left and to the right, so the
    /// whole page is inside the card's clip. The right is more than 0 only near the screen's left edge.
    pub fn card_span(&self) -> (f64, f64) {
        let (left, width) = self.page;
        (left, (SIDE - left + width - CARD_W).max(0.0))
    }

    /// Before the frame's places are taken: tells the menu how much of the 72 extra points the screen's
    /// left edge takes away, and the card the reach and width the menu now has.
    pub fn fit_page(&mut self, menu: &mut CornerMenu, slot: Rect, screen: Rect) {
        menu.short_left = open_in_place::short_left(slot, screen, self.card_h);
        self.set_page(menu.page_reach().0, menu.drawn_w());
    }

    /// The window's room: the page at its widest, so the window need not change as the width glides.
    pub fn wide_room(&self, slot: Rect, screen: Rect, above: f64) -> Rect {
        open_in_place::page_rect(slot, screen, self.card_h + above, WIDE_W)
    }

    /// A card-local x as an x of the bar's own rows (0 is the bar's left edge).
    pub fn bar_x(&self, cx: f64) -> f64 { cx - SIDE + self.page.0 }

    /// The bar's top-left corner as a window point (top-left origin), so a part placed in the bar's
    /// own coordinates, like the Browse search box, can be placed in the window.
    pub fn bar_origin(&self) -> (f64, f64) {
        (self.card_x + SIDE - self.page.0, self.card_y + self.card_h - self.footer_h + self.chips_h)
    }

    /// True when a window-local point is on the message bar: its strip, an open list or page and
    /// the typing line. A point of the extra room beside a narrow bar is not.
    pub fn on_bar(&self, x: f64, y: f64) -> bool {
        let (bx, by) = (self.bar_x(x - self.card_x), y - self.card_y - (self.card_h - self.footer_h + self.chips_h));
        self.footer_h > 0.0 && bx >= 0.0 && bx < self.page.1 && by >= 0.0 && y - self.card_y < self.card_h
    }

    /// The bar as drawn for `state` in a column at `column`: the strip, an open list or page and
    /// the typing line. Not the chat above it, the chip row, or the unseen room at each side.
    pub fn bar_box(&self, column: (f64, f64, f64, f64), state: &FooterState) -> (f64, f64, f64, f64) {
        let h = self.footer_h - if state.count() > 0 { CHIPS_H } else { 0.0 };
        (column.0 + SIDE - self.page.0, column.1 + self.card_h - h, self.page.1, h)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corner_column::page_width::{NARROW_W, WIDE_W};
    use objc2_quartz_core::CALayer;

    fn card(left: f64, width: f64) -> CardLayers {
        let mut c = CardLayers::new(&CALayer::new());
        (c.card_h, c.footer_h, c.card_x, c.card_y) = (300.0, 100.0, 50.0, 20.0);
        c.set_page(left, width);
        c
    }

    #[test]
    fn a_narrow_bar_is_where_it_always_was_and_a_wide_one_grows_to_the_left() {
        let (narrow, wide) = (card(0.0, NARROW_W), card(72.0, WIDE_W));
        let col = (10.0, 5.0, CARD_W, 400.0);
        let (n, w) = (narrow.bar_box(col, &FooterState::default()), wide.bar_box(col, &FooterState::default()));
        assert_eq!((n.0, n.2), (10.0 + SIDE, NARROW_W));
        assert_eq!((w.2, w.0 + w.2), (WIDE_W, n.0 + n.2), "420 wide with the right edge of the 348 bar");
        assert_eq!((narrow.card_span(), wide.card_span()), ((0.0, 0.0), (72.0, 0.0)));
    }

    #[test]
    fn only_the_wide_bar_takes_the_points_of_the_extra_room() {
        let (narrow, wide) = (card(0.0, NARROW_W), card(72.0, WIDE_W));
        let y = 20.0 + 300.0 - 50.0;
        let x = 50.0 - 40.0;
        assert!(wide.on_bar(x, y) && !narrow.on_bar(x, y), "40 points left of the column is on the wide bar only");
        assert!(!wide.on_bar(50.0 - 73.0, y), "past the 72 is on nothing");
        assert!(narrow.on_bar(50.0 + SIDE + 1.0, y) && wide.on_bar(50.0 + SIDE + 1.0, y));
        assert!(!wide.on_bar(50.0 + SIDE + WIDE_W - 72.0, y), "the right edge is the 348 bar's");
    }

    #[test]
    fn a_click_in_the_left_72_lands_on_the_wide_page_and_on_nothing_for_a_narrow_one() {
        use crate::native::card_layers::CardHit;
        use crate::native::settings_pages::one_model::fixtures::{mixed, models_page};
        objc2::rc::autoreleasepool(|_| {
            let mut c = models_page(mixed());
            assert!(c.thread.menu.lists.open_one(1), "a model's page is the wide one");
            let menu = &c.thread.menu;
            let (wide, narrow) = (card(72.0, WIDE_W), card(0.0, NARROW_W));
            let y = 20.0 + 200.0 + 10.0; // the page's top row, 10 points under the footer's top
            let extra = 50.0 + SIDE - 60.0; // 60 points left of the narrow bar's edge
            assert_ne!(wide.hit(extra, y, menu), CardHit::Outside, "the wide page takes it");
            assert_eq!(narrow.hit(extra, y, menu), CardHit::Outside, "a narrow page takes nothing there");
            assert_eq!(wide.hit(50.0 - 73.0, y, menu), CardHit::Outside, "and nothing past the 72");
            assert_eq!(narrow.hit(50.0 - 1.0, 20.0 + 5.0, menu), CardHit::Outside, "thread cards and the typing bar keep their 348 column: left of it is outside");
            assert_eq!(narrow.card_span(), (0.0, 0.0));
        });
    }

    #[test]
    fn the_bars_backing_is_as_wide_as_the_page_drawn_on_it() {
        use crate::native::settings_pages::one_model::fixtures::{mixed, models_page};
        use crate::native::thread::column_parts::drawn_column::Column;
        objc2::rc::autoreleasepool(|_| {
            let mut menu = models_page(mixed()).thread.menu.clone();
            let mut seen = Vec::new();
            for case in ["models", "one model", "browse", "near the left edge"] {
                match case {
                    "one model" => assert!(menu.lists.open_one(1)),
                    "browse" => menu.lists.open_browse(0.0),
                    "near the left edge" => menu.short_left = 42.0,
                    _ => {}
                }
                let (mut c, mut state) = (Column::new("dark"), FooterState::default());
                c.thread.menu = menu.clone();
                let (shape, backing) = c.bar(&mut state, &menu, 640.0);
                let rows = c.named("model-strip")[0];
                assert_eq!((backing.0, backing.2), (rows.0, rows.2), "{case}: the page's rows stand on the backing, side to side");
                assert_eq!(shape, backing, "{case}: the grow out of the pill ends as the backing");
                assert_eq!(backing.1 + backing.3, c.card.card_h, "{case}: the backing keeps its foot");
                // Drawn for real: solid 10 points inside the backing's left edge, clear 10 points outside it.
                let (pic, y) = (c.picture(), backing.1 + backing.3 / 2.0);
                if backing.0 >= 0.0 { assert_eq!((pic.at(backing.0 + 10.0, y), pic.at(backing.0 - 10.0, y)), (255, 0), "{case}"); }
                seen.push((backing.0, backing.2));
            }
            assert_eq!(seen, [(SIDE, NARROW_W), (SIDE - 72.0, WIDE_W), (SIDE - 72.0, WIDE_W), (SIDE - 30.0, WIDE_W)]);
        });
    }

    #[test]
    fn near_the_left_edge_the_page_reaches_right_instead() {
        let c = card(30.0, WIDE_W);
        assert_eq!(c.card_span(), (30.0, SIDE - 30.0 + WIDE_W - CARD_W));
        assert!(c.card_span().1 > 0.0);
    }
}
