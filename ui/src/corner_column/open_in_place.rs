//! Where the open bar stands: on the pill's own spot, centred on the pill with its lower edge
//! level with the pill's, growing upward, then moved the shortest way to lie 16 points inside the
//! screen the pill is on. Pure math in global points, origin top-left, so it runs with no window.

use super::placement::Rect;
use super::{COLUMN_W, CONTENT_W, SCREEN_EDGE, SIDE, TALLEST};

/// The screen (usable area) nearest the pill's middle; the first one wins a tie.
pub fn screen_of(pill: Rect, screens: &[Rect]) -> Rect {
    let c = (pill.0 + pill.2 / 2.0, pill.1 + pill.3 / 2.0);
    let far = |s: &Rect| {
        let (x, y) = (c.0.max(s.0).min(s.0 + s.2), c.1.max(s.1).min(s.1 + s.3));
        (x - c.0).powi(2) + (y - c.1).powi(2)
    };
    screens.iter().copied().min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or((0.0, 25.0, 1440.0, 875.0))
}

/// The tallest the bar may be on `screen`: 640, or the screen less 16 at each end.
pub fn tallest(screen: Rect) -> f64 { TALLEST.min(screen.3 - 2.0 * SCREEN_EDGE).max(0.0) }

fn fit(v: f64, lo: f64, hi: f64) -> f64 { v.min(hi).max(lo) }

/// The bar's rectangle for content `wanted_h` tall. It is `COLUMN_W` wide: the visible bar
/// (`CONTENT_W`) plus `SIDE` of unseen room each side. The visible bar is centred on the pill's
/// middle with its lower edge level with the pill's, then moved the shortest way (sideways, up
/// near the foot, down when there is no room above) to lie `SCREEN_EDGE` inside `screen`.
pub fn bar_rect(pill: Rect, screen: Rect, wanted_h: f64) -> Rect {
    let h = wanted_h.max(0.0).min(tallest(screen));
    let left = screen.0 + SCREEN_EDGE;
    let x = fit(pill.0 + pill.2 / 2.0 - CONTENT_W / 2.0, left, left.max(screen.0 + screen.2 - SCREEN_EDGE - CONTENT_W));
    let bottom = (pill.1 + pill.3).min(screen.1 + screen.3 - SCREEN_EDGE);
    let top = (bottom - h).max(screen.1 + SCREEN_EDGE);
    (x - SIDE, top, COLUMN_W, h)
}

/// The column of a page `content_w` wide (`SIDE` of unseen room each side). A narrow page is
/// `bar_rect`. A wider one keeps the right edge the narrow page had and grows to the left; where
/// that would pass `SCREEN_EDGE` from the screen's left edge, the whole page moves right just
/// enough to lie inside the screen (the left edge wins on a screen too small for both).
pub fn page_rect(pill: Rect, screen: Rect, wanted_h: f64, content_w: f64) -> Rect {
    let narrow = bar_rect(pill, screen, wanted_h);
    let w = content_w.max(CONTENT_W) + 2.0 * SIDE;
    let right = narrow.0 + narrow.2;
    let most = screen.0 + screen.2 - SCREEN_EDGE + SIDE - w;
    (fit(right - w, screen.0 + SCREEN_EDGE - SIDE, most.max(screen.0 + SCREEN_EDGE - SIDE)), narrow.1, w, narrow.3)
}

/// How much of the 72 points a wide page grows to the left is taken away by the screen's left
/// edge here (0 to 72): the part the widest page is moved right to stay on screen.
pub fn short_left(pill: Rect, screen: Rect, wanted_h: f64) -> f64 {
    super::page_width::EXTRA_W - (bar_rect(pill, screen, wanted_h).0 - page_rect(pill, screen, wanted_h, super::page_width::WIDE_W).0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corner_column::Corner;

    /// A 1440 x 900 screen less a 25 pt menu bar and a 70 pt Dock.
    const SCREEN: Rect = (0.0, 25.0, 1440.0, 805.0);
    const PILL_SIZE: (f64, f64) = (60.0, 24.0);

    fn pill_at(x: f64, y: f64) -> Rect { (x, y, PILL_SIZE.0, PILL_SIZE.1) }
    /// The part of the column the eye sees.
    fn seen(c: Rect) -> Rect { (c.0 + SIDE, c.1, c.2 - 2.0 * SIDE, c.3) }
    fn inside_by_16(r: Rect, s: Rect) -> bool {
        r.0 >= s.0 + 16.0 && r.1 >= s.1 + 16.0 && r.0 + r.2 <= s.0 + s.2 - 16.0 && r.1 + r.3 <= s.1 + s.3 - 16.0
    }

    #[test]
    fn the_bar_opens_centred_on_the_pill_with_level_lower_edges_and_grows_upward() {
        let spots = [(690.0, 500.0), (400.0, 400.0), (900.0, 600.0), (300.0, 330.0), (1000.0, 450.0), (720.0, 700.0)];
        for (x, y) in spots {
            let pill = pill_at(x, y);
            let mut lower = None;
            for wanted in [76.0, 150.0, 260.0, 300.0] {
                let bar = seen(bar_rect(pill, SCREEN, wanted));
                assert_eq!((bar.2, bar.3), (348.0, wanted), "{pill:?}");
                assert_eq!(bar.0 + bar.2 / 2.0, pill.0 + pill.2 / 2.0, "centred on the pill's middle {pill:?}");
                assert_eq!(bar.1 + bar.3, pill.1 + pill.3, "lower edges level {pill:?}");
                assert_eq!(*lower.get_or_insert(bar.1 + bar.3), bar.1 + bar.3, "the lower edge stays while it grows");
            }
            let (short, tall) = (bar_rect(pill, SCREEN, 100.0), bar_rect(pill, SCREEN, 300.0));
            assert_eq!(short.1 - tall.1, 200.0, "the top moves up by what it grew");
        }
        println!("the bar opens centred on the pill with level lower edges and grows upward: ok");
    }

    #[test]
    fn near_an_edge_the_bar_moves_the_shortest_way_to_stay_sixteen_points_inside() {
        let (right, foot) = (SCREEN.0 + SCREEN.2 - 60.0, SCREEN.1 + SCREEN.3 - 24.0);
        let (mid_x, mid_y) = (690.0, 400.0);
        let cases = [
            ("top left", 0.0, 25.0), ("top right", right, 25.0), ("bottom left", 0.0, foot), ("bottom right", right, foot),
            ("top middle", mid_x, 25.0), ("bottom middle", mid_x, foot), ("left middle", 0.0, mid_y), ("right middle", right, mid_y),
        ];
        for (name, x, y) in cases {
            let pill = pill_at(x, y);
            for wanted in [76.0, 260.0, 640.0] {
                let c = bar_rect(pill, SCREEN, wanted);
                let bar = seen(c);
                assert!(inside_by_16(bar, SCREEN), "{name} {wanted}: {bar:?}");
                // The shortest way: only the axis that had to move differs from the plain spot.
                let plain_x = pill.0 + pill.2 / 2.0 - 174.0;
                let moved_x = (bar.0 - plain_x).abs();
                assert_eq!(moved_x > 0.0, plain_x < 16.0 || plain_x + 348.0 > 1424.0, "{name}: sideways only at a side edge");
                if bar.0 != plain_x { assert!(bar.0 == 16.0 || bar.0 + 348.0 == 1424.0, "{name}: it stops 16 from the side"); }
                if bar.1 + bar.3 != pill.1 + pill.3 { assert!(bar.1 == 41.0 || bar.1 + bar.3 == 830.0 - 16.0, "{name}: moved to the 16 point line"); }
            }
        }
        // 6 points from the right edge of the screen: half the bar would hang off without the move.
        let near = seen(bar_rect(pill_at(1374.0, 400.0), SCREEN, 200.0));
        assert_eq!(near.0 + near.2, 1424.0, "pulled left to 16 from the edge");
        // Up near the foot: a pill resting on the foot lifts the bar's lower edge to 16 above it.
        let foot_bar = seen(bar_rect(pill_at(690.0, 820.0), SCREEN, 200.0));
        assert_eq!(foot_bar.1 + foot_bar.3, 814.0, "lifted so the lower edge is 16 inside");
        // 45 points under the top: there is no room above for a tall bar, so it goes down.
        let high = pill_at(690.0, 45.0 + 25.0);
        let tall = seen(bar_rect(high, SCREEN, 300.0));
        assert_eq!((tall.1, tall.1 + tall.3), (41.0, 341.0), "down: its top at 16 under the menu bar");
        println!("near an edge the bar moves the shortest way to stay sixteen points inside: ok");
    }

    #[test]
    fn a_long_chat_stops_at_the_limit_and_a_small_screen_keeps_all_of_the_bar() {
        let pill = pill_at(690.0, 700.0);
        assert_eq!(bar_rect(pill, SCREEN, 5000.0).3, 640.0, "never taller than 640");
        assert_eq!(tallest(SCREEN), 640.0);
        let small: Rect = (0.0, 0.0, 800.0, 500.0);
        assert_eq!(tallest(small), 468.0, "the screen less 32");
        for (x, y) in [(0.0, 0.0), (740.0, 476.0), (370.0, 476.0), (370.0, 0.0), (0.0, 250.0), (740.0, 250.0), (370.0, 250.0)] {
            for wanted in [76.0, 300.0, 468.0, 640.0, 9000.0] {
                let bar = seen(bar_rect(pill_at(x, y), small, wanted));
                assert!(inside_by_16(bar, small), "{x} {y} {wanted}: {bar:?}");
                assert!(bar.3 <= 468.0 && bar.3 <= 640.0);
            }
        }
        let full = bar_rect(pill_at(370.0, 476.0), small, 9000.0);
        assert_eq!((full.1, full.3), (16.0, 468.0), "the whole bar is on an 800 by 500 screen");
        println!("a long chat stops at the limit and a small screen keeps all of the bar: ok");
    }

    #[test]
    fn a_wide_page_keeps_its_right_edge_and_stays_on_screen() {
        use crate::corner_column::page_width::{NARROW_W, WIDE_W};
        let small: Rect = (0.0, 0.0, 800.0, 500.0);
        for screen in [SCREEN, small] {
            for x in [0.0, 5.0, 60.0, 200.0, 330.0, 700.0, screen.0 + screen.2 - 60.0] {
                for h in [76.0, 183.0, 300.0] {
                    let pill = pill_at(x, screen.1 + screen.3 - 100.0);
                    let (narrow, wide) = (seen(page_rect(pill, screen, h, NARROW_W)), seen(page_rect(pill, screen, h, WIDE_W)));
                    assert_eq!(page_rect(pill, screen, h, NARROW_W), bar_rect(pill, screen, h), "a narrow page is the plain bar");
                    assert_eq!((wide.2, wide.1, wide.3), (420.0, narrow.1, narrow.3), "{pill:?}: 420 wide, same top and height");
                    assert!(inside_by_16(wide, screen), "{pill:?} {screen:?}: the whole page is on screen {wide:?}");
                    // Room on the left: the right edge is where the narrow page had it. Otherwise the page moves right and sits 16 from the edge.
                    if narrow.0 + narrow.2 - 420.0 >= screen.0 + 16.0 { assert_eq!(wide.0 + wide.2, narrow.0 + narrow.2, "{pill:?}: right edge stays"); }
                    else { assert_eq!(wide.0, screen.0 + 16.0, "{pill:?}: held 16 from the left edge"); }
                }
            }
        }
        // A pill in the left corner: the narrow page is at 16, the wide one too, so it grows right and not off the screen.
        let corner = pill_at(0.0, 700.0);
        assert_eq!((seen(bar_rect(corner, SCREEN, 200.0)).0, seen(page_rect(corner, SCREEN, 200.0, WIDE_W)).0), (16.0, 16.0));
        // Mid-screen: the page grows by 72 to the left and not to the right.
        let mid = pill_at(700.0, 700.0);
        let (n, w) = (seen(page_rect(mid, SCREEN, 200.0, NARROW_W)), seen(page_rect(mid, SCREEN, 200.0, WIDE_W)));
        assert_eq!((w.0, w.0 + w.2), (n.0 - 72.0, n.0 + n.2));
    }

    #[test]
    fn the_reach_of_a_page_is_where_page_rect_puts_it_at_every_width_of_the_glide() {
        use crate::corner_column::page_width::{reach, WIDE_W};
        let small: Rect = (0.0, 0.0, 800.0, 500.0);
        for screen in [SCREEN, small] {
            for x in [0.0, 5.0, 40.0, 60.0, 100.0, 330.0, 700.0, screen.0 + screen.2 - 60.0] {
                let pill = pill_at(x, screen.1 + screen.3 - 100.0);
                let short = short_left(pill, screen, 183.0);
                assert!((0.0..=72.0).contains(&short), "{x}: {short}");
                for drawn in [348.0, 349.0, 372.0, 384.0, 400.0, 419.0, WIDE_W] {
                    let (narrow, page) = (bar_rect(pill, screen, 183.0), page_rect(pill, screen, 183.0, drawn));
                    let (left, right) = reach(drawn, short);
                    assert_eq!(narrow.0 - page.0, left, "{x} {drawn}: left side");
                    assert_eq!((page.0 + page.2) - (narrow.0 + narrow.2), right, "{x} {drawn}: right side");
                }
            }
        }
        assert_eq!(short_left(pill_at(700.0, 700.0), SCREEN, 200.0), 0.0, "mid-screen: the whole 72 is there");
        assert_eq!(short_left(pill_at(0.0, 700.0), SCREEN, 200.0), 72.0, "in the left corner: none of it");
    }

    #[test]
    fn the_bar_opens_on_the_screen_the_pill_is_on() {
        let first: Rect = (0.0, 25.0, 1440.0, 805.0);
        let second: Rect = (1440.0, 0.0, 1280.0, 720.0);
        let left_of: Rect = (-1280.0, 200.0, 1280.0, 600.0);
        let screens = [first, second, left_of];
        for (pill, want) in [(pill_at(1500.0, 300.0), second), (pill_at(1200.0, 300.0), first), (pill_at(-500.0, 400.0), left_of), (pill_at(2650.0, 690.0), second)] {
            let screen = screen_of(pill, &screens);
            assert_eq!(screen, want, "{pill:?}");
            let bar = seen(bar_rect(pill, screen, 300.0));
            assert!(inside_by_16(bar, want), "{pill:?} {bar:?} is inside its own screen");
        }
        // At the second screen's right edge the bar is held by that screen's edge, not the first one's.
        let edge = seen(bar_rect(pill_at(2650.0, 400.0), second, 200.0));
        assert_eq!(edge.0 + edge.2, 2720.0 - 16.0);
        assert_eq!(screen_of(pill_at(10.0, 10.0), &[]), (0.0, 25.0, 1440.0, 875.0), "no screens falls back");
        println!("the bar opens on the screen the pill is on: ok");
    }

    #[test]
    fn the_corner_setting_no_longer_moves_the_bar() {
        let dir = std::env::temp_dir().join(format!("leko-open-in-place-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("pill-config.json");
        let pill = pill_at(600.0, 700.0);
        let mut bars = Vec::new();
        for text in [r#"{"threadCorner":"bottom-right"}"#, r#"{"threadCorner":"bottom-left"}"#, r#"{"theme":"dark"}"#] {
            std::fs::write(&path, text).unwrap();
            let config = crate::timer_poll::read_config(&dir);
            assert_eq!(config.theme.is_empty(), false, "the file still loads: {text}");
            assert_eq!(config.thread_corner, Corner::parse(serde_json::from_str::<serde_json::Value>(text).unwrap().get("threadCorner").and_then(|v| v.as_str())), "still read");
            // bar_rect takes no corner at all: the saved value has nothing to act on.
            bars.push(bar_rect(pill, SCREEN, 300.0));
        }
        assert!(bars.windows(2).all(|w| w[0] == w[1]), "the same place for all three: {bars:?}");
        assert_eq!(seen(bars[0]).0 + 174.0, 630.0, "centred on the pill, not in a corner");
        let app = include_str!("../native/app.rs");
        assert!(!app.contains("self.corner") && !app.contains("column_rect"), "the app places the bar without the setting");
        std::fs::remove_dir_all(dir).unwrap();
        println!("the corner setting no longer moves the bar: ok");
    }

    /// The app's own steps on the real column: size the bar, lay the thread out, place the column
    /// on `pill`, then read the bar from the layer that draws it. Returns the column and that bar
    /// on the screen, and the thread's own height.
    #[cfg(target_os = "macos")]
    fn drawn(pill: Rect, settings: bool, chat: bool) -> (Rect, Rect, f64) {
        use crate::native::thread::{column_parts::drawn_column::Column, corner_menu::CornerMenu};
        let (mut c, mut state, mut menu) = (Column::new("dark"), crate::native::footer::mode::FooterState::default(), CornerMenu::default());
        if settings { menu.lists.open = crate::native::model_strip::strip_lists::Open::Menu; }
        if chat { c.say("", "Hello.", &[], &[]); }
        let (_, bar) = c.bar(&mut state, &menu, tallest(SCREEN));
        let column = bar_rect(pill, SCREEN, c.card.card_h);
        (column, (column.0 + bar.0, column.1 + bar.1, bar.2, bar.3), c.card.report()["content_h"].as_f64().unwrap())
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_bar_as_drawn_keeps_sixteen_points_from_every_edge_with_no_chat() {
        use crate::corner_column::placement::takes_point;
        use crate::native::footer::layout::card_height;
        objc2::rc::autoreleasepool(|_| {
            let (top, foot) = (SCREEN.1 + 16.0, SCREEN.1 + SCREEN.3 - 16.0);
            let sizes = [(false, 76.0), (true, 183.0)];
            // Near the top: the top middle, both top corners, and 26 points lower. Settings grows down.
            for (x, y) in [(690.0, 32.0), (1370.0, 32.0), (0.0, 25.0), (1370.0, 58.0)] {
                for (settings, tall) in sizes {
                    let (column, bar, _) = drawn(pill_at(x, y), settings, false);
                    assert_eq!((bar.1, bar.3), (top, tall), "{x} {y}: the drawn bar is not 16 under the menu bar");
                    assert_eq!(column, (bar.0 - SIDE, bar.1, COLUMN_W, bar.3), "{x} {y}: unseen room above the bar");
                    assert!(inside_by_16(bar, SCREEN), "{x} {y}: {bar:?}");
                }
            }
            // On the foot the lower edge is 16 inside; mid-screen it is level with the pill's and Settings grows up.
            for (x, y, lower) in [(690.0, 806.0, foot), (1370.0, 806.0, foot), (690.0, 400.0, 424.0)] {
                for (settings, tall) in sizes {
                    let (_, bar, _) = drawn(pill_at(x, y), settings, false);
                    assert_eq!((bar.1 + bar.3, bar.3), (lower, tall), "{x} {y}");
                    assert!(inside_by_16(bar, SCREEN), "{x} {y}: {bar:?}");
                }
            }
            // With a chat nothing moved: the column has the height it always had, its top is what
            // stays 16 inside, and the bar is its foot.
            let (column, bar, content) = drawn(pill_at(690.0, 32.0), false, true);
            assert_eq!(column.3, card_height(6.0, content, 76.0, 640.0, 60.0));
            assert!(content > 0.0 && column.3 > 60.0 + 76.0, "a one-line chat is taller than the old minimum: {column:?}");
            assert_eq!((column.1, bar.1 + bar.3, bar.3), (top, top + column.3, 76.0));
            // Clicks: 30 points above the plain bar belong to the app behind. Above the bar of a
            // chat they are the thread's, gaps between bubbles included.
            let pill = pill_at(690.0, 400.0);
            let (plain, bar, _) = drawn(pill, false, false);
            assert!(!takes_point(pill, Some(plain), (bar.0 + 100.0, bar.1 - 30.0)), "unseen room over the plain bar takes clicks");
            assert!(takes_point(pill, Some(plain), (bar.0 + 100.0, bar.1 + 30.0)));
            let (chat, bar, _) = drawn(pill, false, true);
            assert!(takes_point(pill, Some(chat), (bar.0 + 100.0, bar.1 - 30.0)));
        });
        // The steps above are the app's: it places and takes clicks by the column's own height.
        assert!(include_str!("../native/app.rs").contains("open_in_place::bar_rect(self.slot, screen, self.card.card_h)"));
        assert!(include_str!("../native/rest_pill/grow_layers.rs").contains("take: big.then_some(held.bar)"));
        println!("the bar as drawn keeps sixteen points from every edge with no chat: ok");
    }
}
