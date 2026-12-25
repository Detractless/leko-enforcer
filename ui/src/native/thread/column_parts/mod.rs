//! The chat column's look with no box around it: what the root draws (nothing), where the
//! thread fades to clear, the spans bubbles and tables keep, and which reply shows thumbs.
//! Plain rules here; the layers that draw them live beside this folder.

pub mod part_backing;

use crate::corner_column::{CONTENT_W, SIDE};
use crate::native::palette::think_pulse;

/// The share of the content width a user bubble and a reply bubble may take at most.
pub const USER_SHARE: f64 = 0.90;
pub const REPLY_SHARE: f64 = 0.88;
/// The fades: 22 pt at the top after a 4 pt clear lead-in, 26 pt at the bottom.
pub const FADE_TOP: f64 = 22.0;
pub const FADE_LEAD: f64 = 4.0;
pub const FADE_BOTTOM: f64 = 26.0;

/// Where a user bubble `w` wide starts: it ends at the content's right edge.
pub fn user_left(w: f64) -> f64 { SIDE + CONTENT_W - w }

/// The mask over a thread view `h` tall, as (place, strength) from the top (0) to the bottom
/// (1). Strength 0 is fully clear, so the screen behind shows there. The top fade is on only
/// when scrolled away from the top, the bottom one only when more thread waits below.
pub fn fade_stops(top: bool, bottom: bool, h: f64) -> [(f64, f64); 5] {
    let h = h.max(1.0);
    let end = ((FADE_TOP + FADE_LEAD) / h).min(0.5);
    let start = (1.0 - FADE_BOTTOM / h).max(0.5);
    let (t, b) = (if top { 0.0 } else { 1.0 }, if bottom { 0.0 } else { 1.0 });
    [(0.0, t), ((FADE_LEAD / h).min(end), t), (end, 1.0), (start, 1.0), (1.0, b)]
}

/// How strong the newest reply's text is drawn: it pulses while Maeve is thinking. Nothing
/// else shows thinking, since the column has no border to tint.
pub fn body_opacity(thinking: bool, now: f64) -> f32 {
    if thinking { think_pulse(now) as f32 } else { 1.0 }
}

/// Which block shows thumbs: only the last reply of the thread, once it is finished.
/// `earlier` says, per earlier turn, whether it holds a finished reply. The newest block
/// owns the thumbs unless it is blank; while it is still being answered, nothing shows them.
pub fn thumbs_owner(earlier: &[bool], live_finished: bool, live_blank: bool) -> Option<usize> {
    if !live_blank { return live_finished.then_some(earlier.len()); }
    earlier.last().copied().unwrap_or(false).then(|| earlier.len() - 1)
}

#[cfg(all(test, target_os = "macos"))]
pub(crate) mod drawn_column;

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::drawn_column::{holds, Area, Column, LONG};
    use super::part_backing::TABLE_RADIUS;
    use super::*;
    use crate::corner_column::COLUMN_W;
    use crate::native::footer::layout::{composer_layout_for, BTN_SIZE};
    use crate::native::footer::mode::FooterState;
    use crate::native::palette::palette;
    use crate::native::pill_layers::measure;
    use crate::native::thread::corner_menu::TOP_MARGIN as STRIP_H;
    use objc2::rc::autoreleasepool;
    use objc2_app_kit::NSFont;
    use serde_json::json;

    #[test]
    fn the_column_draws_no_box_fill_border_or_shadow_in_any_state() {
        autoreleasepool(|_| {
            for theme in ["dark", "light"] {
                for state in ["idle", "thinking", "replying"] {
                    let why = format!("{theme}, {state}");
                    let mut c = Column::new(theme);
                    c.say("How long was I on video sites?", "About two hours today.", &[], &[]);
                    if state != "idle" { c.keep(); }
                    if state == "thinking" { c.flow.open_query("And yesterday?", None); }
                    if state == "replying" { c.flow.open(0.0, &json!({ "query": "And yesterday?" }), "A bit less, about ninety minutes.", vec![], vec![], false); }
                    c.show(640.0, 0.0);
                    for layer in c.shell() {
                        assert!(layer.backgroundColor().is_none(), "a fill sits behind the thread ({why})");
                        assert_eq!((layer.borderWidth(), layer.cornerRadius(), layer.shadowOpacity()), (0.0, 0.0, 0.0), "{why}");
                    }
                    // Drawn for real: the margins beside the parts are fully clear, top to bottom,
                    // and so is a whole row between two parts. The parts themselves are solid.
                    let pic = c.picture();
                    let under_strip = (STRIP_H * 2.0) as usize;
                    assert!((0..pic.rows).all(|y| (0..22).all(|x| pic.pixel(x, y) == 0)), "something is drawn left of the parts ({why})");
                    assert!((under_strip..pic.rows).all(|y| (722..pic.w).all(|x| pic.pixel(x, y) == 0)), "something is drawn right of the parts ({why})");
                    let solid = |y: usize| (0..pic.w).any(|x| pic.pixel(x, y) == 255);
                    let clear = |y: usize| (0..pic.w).all(|x| pic.pixel(x, y) == 0);
                    let last = (under_strip..pic.rows).rev().find(|&y| solid(y)).expect("a solid part");
                    assert!((under_strip..last).any(clear), "no clear gap between the parts ({why})");
                    // While Maeve thinks, the newest reply's words pulse; nothing else shows it.
                    let live = c.texts().pop().expect("the newest reply's words").2;
                    for now in [0.0, 350.0, 700.0] {
                        c.show(640.0, now);
                        let want = if state == "thinking" { think_pulse(now) as f32 } else { 1.0 };
                        assert_eq!((live.opacity(), body_opacity(state == "thinking", now)), (want, want), "at {now} ms ({why})");
                    }
                }
            }
            assert!(think_pulse(0.0) < think_pulse(350.0) && think_pulse(350.0) < think_pulse(700.0), "the pulse moves");
            // The column's own code gives it no fill, border, corner or shadow.
            let source = include_str!("../../card_layers.rs");
            for word in ["setBackgroundColor", "setBorder", "setCornerRadius", "setShadow"] { assert!(!source.contains(word), "{word} is back on the column"); }
        });
    }

    #[test]
    fn an_overflowing_thread_fades_to_clear_at_the_top_and_bottom_with_no_scrollbar() {
        // The rule: the same lengths as inside the old card, ending fully clear.
        assert_eq!((FADE_LEAD, FADE_TOP, FADE_BOTTOM), (4.0, 22.0, 26.0));
        let h = 300.0;
        let both = fade_stops(true, true, h);
        assert_eq!(both.map(|s| s.1), [0.0, 0.0, 1.0, 1.0, 0.0]);
        assert_eq!(both.map(|s| (s.0 * h).round()), [0.0, 4.0, 26.0, 274.0, 300.0]);
        assert_eq!(fade_stops(false, true, h).map(|s| s.1), [1.0, 1.0, 1.0, 1.0, 0.0], "no top fade at the very top");
        assert_eq!(fade_stops(true, false, h).map(|s| s.1), [0.0, 0.0, 1.0, 1.0, 1.0], "no bottom fade at the very bottom");
        for short in [10.0, 40.0] {
            let places = fade_stops(true, true, short).map(|s| s.0);
            assert!(places.windows(2).all(|w| w[0] <= w[1]) && places[0] == 0.0 && places[4] == 1.0, "{short} pt: {places:?}");
        }
        autoreleasepool(|_| {
            // One reply far taller than its room: at x = 16 its bubble fills the whole view.
            let mut c = Column::new("dark");
            c.say("Tell me everything", &[LONG; 14].join(" "), &[], &[]);
            c.show(300.0, 0.0);
            let view_h = c.card.report()["view_h"].as_f64().unwrap();
            assert!(c.card.card_h == 300.0 && c.card.content_h > view_h + 200.0, "the thread does not overflow");
            let (top, bottom) = (STRIP_H, STRIP_H + view_h);
            let sorted = |mut ends: [u8; 2]| { ends.sort(); ends };
            // In the middle: clear at both ends of the view, part way through each fade, solid between.
            c.card.scroll_by(1.0e6);
            c.card.scroll_by(-80.0);
            c.show(300.0, 0.0);
            let (pic, report) = (c.picture(), c.card.report());
            assert_eq!((c.card.scroll, &report["fade_top"], &report["fade_bottom"]), (80.0, &json!(true), &json!(true)));
            assert_eq!((pic.at(16.0, top + 1.0), pic.at(16.0, top + 40.0), pic.at(16.0, bottom - 40.0)), (0, 255, 255));
            assert!((60..200).contains(&pic.at(16.0, top + 15.0)) && (60..200).contains(&pic.at(16.0, bottom - 13.0)), "the fades are not gradual");
            assert!(pic.at(16.0, bottom - 0.5) < 16, "the bottom fade does not end clear");
            assert!(sorted(c.mask_ends())[1] <= 4, "both ends of the mask are clear: {:?}", c.mask_ends());
            // No scrollbar: the margin right of the bubbles is fully clear all the way down.
            assert!(((top * 2.0) as usize..pic.rows).all(|y| (722..pic.w).all(|x| pic.pixel(x, y) == 0)), "something is drawn in the right margin");
            for source in [include_str!("../../card_layers.rs"), include_str!("../bubble_layers.rs")] {
                let lower = source.to_lowercase();
                assert!(!lower.contains("scroller") && !lower.contains("scrollbar") && !lower.contains("scroll_bar"));
            }
            // At the very top the top fade is gone: the first bubble is fully solid right under the strip.
            c.card.scroll_by(1.0e6);
            c.show(300.0, 0.0);
            let (pic, report) = (c.picture(), c.card.report());
            assert_eq!((c.card.scroll, &report["fade_top"], &report["fade_bottom"]), (0.0, &json!(false), &json!(true)));
            assert_eq!(pic.at(354.0, top + 10.0), 255, "the first bubble is faded at the very top");
            assert!(pic.at(16.0, bottom - 0.5) < 16, "the bottom fade is gone at the very top");
            let ends = sorted(c.mask_ends());
            assert!(ends[0] <= 4 && ends[1] == 255, "one end of the mask stays solid at the very top: {ends:?}");
            // At the very bottom the bottom fade is gone and the top one is back.
            c.card.scroll_by(-1.0e6);
            c.show(300.0, 0.0);
            let (pic, report) = (c.picture(), c.card.report());
            assert_eq!((c.card.scroll, &report["fade_top"], &report["fade_bottom"]), (c.card.content_h - view_h, &json!(true), &json!(false)));
            assert_eq!(pic.at(16.0, top + 1.0), 0, "the top fade is missing at the very bottom");
            let ends = sorted(c.mask_ends());
            assert!(ends[0] <= 4 && ends[1] == 255, "one end of the mask stays solid at the very bottom: {ends:?}");
        });
    }

    #[test]
    fn bubbles_fit_the_316_point_content_width_and_keep_their_sides() {
        assert_eq!((SIDE, CONTENT_W, SIDE + CONTENT_W, USER_SHARE, REPLY_SHARE), (12.0, 348.0, 360.0, 0.90, 0.88));
        assert_eq!((user_left(100.0), user_left(CONTENT_W * USER_SHARE) > SIDE), (260.0, true));
        autoreleasepool(|_| {
            let mut c = Column::new("dark");
            c.say("Hi", "Hello.", &[], &[]);
            c.say(&LONG[..140], LONG, &[], &[]);
            c.show(640.0, 0.0);
            let (users, replies) = (c.named("user-bubble"), c.named("reply-bubble"));
            assert_eq!((users.len(), replies.len()), (2, 2));
            for u in &users {
                assert!(u.0 >= SIDE && u.2 <= CONTENT_W * USER_SHARE + 0.01, "a user bubble is too wide: {u:?}");
                assert!((u.0 + u.2 - 360.0).abs() < 0.01, "a user bubble does not end at x = 360: {u:?}");
            }
            for r in &replies {
                assert!(r.0 == SIDE && r.2 <= CONTENT_W * REPLY_SHARE + 0.01, "a reply bubble leaves its side or is too wide: {r:?}");
            }
            assert!(users[0].2 < 80.0 && replies[0].2 < 80.0, "a short bubble hugs its words");
            assert!(users[1].2 > CONTENT_W * USER_SHARE - 40.0 && replies[1].2 > CONTENT_W * REPLY_SHARE - 40.0, "a long bubble uses its share");
            // Long words wrap inside their bubble, and the layer is tall enough for every line.
            let font = NSFont::systemFontOfSize_weight(12.0, 0.0);
            let line = measure("One line", &font, 1.0e4).1;
            let texts = c.texts();
            for bubble in [users[1], replies[1]] {
                let (at, words, layer) = texts.iter().find(|t| holds(bubble, t.0)).expect("the bubble's words");
                assert!(layer.isWrapped() && words.len() >= 100 && at.3 > 2.5 * line, "long words stay on one line: {at:?}");
                assert!(measure(words, &font, at.2).1 <= at.3 + 0.5, "words are cut off: {at:?}");
                assert!(bubble.1 + bubble.3 <= c.card.content_h, "a bubble runs past the thread");
            }
        });
    }

    #[test]
    fn a_table_fits_the_column_on_one_backing_and_wraps_long_cells() {
        autoreleasepool(|_| {
            let two = (vec!["Site", "Time today"], vec![vec![LONG, "1h 20m"], vec!["Short", "5m"]]);
            let four = (vec!["Rule", "What it does", "Days", "Hours"], vec![vec![LONG, LONG, "Monday to Friday", "9:00 to 17:00"], vec!["a", "b", "c", "d"]]);
            let fonts = [NSFont::systemFontOfSize_weight(10.5, 0.4), NSFont::systemFontOfSize_weight(11.5, 0.0), NSFont::monospacedSystemFontOfSize_weight(11.5, 0.0)];
            for (columns, rows) in [two, four] {
                let mut c = Column::new("light");
                c.say("Show my rules", "Here they are.", &columns, &rows);
                c.show(640.0, 0.0);
                let backs = c.named("table-backing");
                assert_eq!(backs.len(), 1, "one backing for the whole table");
                let (b, n) = (backs[0], columns.len());
                assert_eq!((b.0, b.0 + b.2), (12.0, 360.0));
                let cells: Vec<_> = c.texts().into_iter().filter(|t| t.0.1 >= b.1).collect();
                assert_eq!(cells.len(), n * (rows.len() + 1));
                for (i, (at, words, layer)) in cells.iter().enumerate() {
                    let font = &fonts[if i < n { 0 } else if i % n == n - 1 { 2 } else { 1 }];
                    assert!(holds(b, *at) && layer.isWrapped(), "cell {i} is drawn outside the backing: {at:?} in {b:?}");
                    assert!(measure(words, font, at.2).1 <= at.3 + 0.5, "cell {i} is cut off: {words}");
                }
                assert!(cells[n].0.3 > 2.0 * cells[2 * n].0.3, "the long cell did not wrap");
                for r in 0..rows.len() {
                    let tallest = cells[r * n..(r + 1) * n].iter().map(|c| c.0.3).fold(0.0, f64::max);
                    assert!(cells[(r + 1) * n].0.1 >= cells[r * n].0.1 + tallest, "row {r} runs into the next one");
                }
                // The backing is solid with rounded corners: clear at the very tip of its corner box.
                let pic = c.picture();
                assert_eq!(TABLE_RADIUS, 10.5);
                assert_eq!((pic.at(b.0 + 3.0, STRIP_H + b.1 + b.3 / 2.0), pic.at(b.0 + 0.5, STRIP_H + b.1 + 0.5)), (255, 0));
            }
        });
    }

    #[test]
    fn the_message_bar_its_buttons_and_the_chips_fit_the_column() {
        let span: Area = (SIDE, 0.0, CONTENT_W, 1.0e4);
        for grow in [0.0, 16.0, 64.0] {
            let lay = composer_layout_for(COLUMN_W, &[], grow, 0);
            assert_eq!(lay.box_rect, (12.0, 0.0, 348.0, 44.0 + grow));
            assert_eq!((BTN_SIZE, lay.mic_rect.2, lay.mic_rect.3, lay.send_rect.2, lay.send_rect.3), (30.0, 30.0, 30.0, 30.0, 30.0));
            assert!(holds(lay.box_rect, lay.mic_rect) && holds(lay.box_rect, lay.send_rect), "a button leaves the bar");
            assert!(lay.mic_rect.0 + 30.0 <= lay.send_rect.0 && lay.send_rect.0 + 30.0 == 360.0 - 7.0, "the buttons are not on the right");
            for dictating in [false, true] {
                let field = lay.field_rect(dictating);
                assert!(field.0 >= lay.box_rect.0 && field.0 + field.2 <= lay.mic_rect.0, "typed text runs under the buttons");
            }
        }
        // Chips that fit stay in one row inside the content span.
        let few = composer_layout_for(COLUMN_W, &["Yes", "No"], 0.0, 0);
        assert!(few.arrows.is_none() && few.chips.len() == 2 && few.chips.iter().all(|c| holds(span, c.1)));
        assert!(few.chips[0].1.0 + few.chips[0].1.2 <= few.chips[1].1.0 && holds(span, few.box_rect) && few.box_rect.1 >= 26.0);
        // Too wide for one row, or a long list: one chip between two arrows, all inside the span.
        let wide = ["Open the usage card", "Show all of my rules", "Turn both of them off"];
        for (labels, current) in [(&wide[..], 1), (&["A", "B", "C", "D", "E"][..], 4)] {
            let lay = composer_layout_for(COLUMN_W, labels, 0.0, current);
            let (prev, next) = lay.arrows.expect("the chip with arrows");
            assert_eq!((lay.chips.len(), lay.chips[0].0), (1, current));
            let chip = lay.chips[0].1;
            assert!(holds(span, prev) && holds(span, chip) && holds(span, next), "the chip row leaves the column");
            assert!(chip.0 + chip.2 <= prev.0 && prev.0 + prev.2 <= next.0 && next.0 + next.2 == 360.0);
        }
        // Drawn for real under a thread: the bar and its buttons land where the layout says.
        autoreleasepool(|_| {
            let (mut c, mut state) = (Column::new("dark"), FooterState::default());
            let menu = crate::native::thread::corner_menu::CornerMenu::default();
            state.top = menu.top_h();
            c.say("Hi", "Hello.", &[], &[]);
            c.card.footer_h = state.height();
            c.show(640.0, 0.0);
            c.card.render_footer(&state, &menu, palette("dark"), false, 0.0);
            let bar = c.named("composer-box");
            assert_eq!((bar.len(), bar[0].0, bar[0].2, bar[0].3), (1, 12.0, 348.0, 76.0), "the closed bar is the 32 pt strip over the 44 pt typing line");
            for name in ["composer-mic", "composer-send"] {
                let button = c.named(name);
                assert!(button.len() == 1 && (button[0].2, button[0].3) == (30.0, 30.0) && holds(bar[0], button[0]), "{name}: {button:?}");
            }
            assert_eq!(c.picture().at(20.0, c.card.card_h - 20.0), 255, "the bar is see-through");
        });
    }

    #[test]
    fn the_grow_shape_ends_as_the_bar_as_drawn_and_nothing_more() {
        use crate::native::model_strip::{model_states::ModelChoice, strip_lists::Open};
        let models = json!({ "modelList": [{ "id": "instant", "name": "Instant", "group": "device", "state": "ready" }, { "id": "claude", "name": "Claude", "group": "tool", "state": "ready" }] });
        autoreleasepool(|_| {
            let mut tall = Vec::new();
            for case in ["no chat", "settings", "models page", "model list", "chips", "tall chat"] {
                let (mut c, mut state) = (Column::new("dark"), FooterState::default());
                let mut menu = crate::native::thread::corner_menu::CornerMenu::default();
                match case {
                    "settings" => menu.lists.open = Open::Menu,
                    "models page" => { menu.lists.follow(ModelChoice::from_value(&models)); menu.lists.show_models_page(); }
                    "model list" => { menu.lists.follow(ModelChoice::from_value(&models)); menu.lists.open = Open::Models; }
                    "chips" => { c.say("Both?", "Which one?", &[], &[]); state.on_reply(&json!({ "footer": { "node": "q", "options": [{ "id": "a", "label": "Yes" }] } })); }
                    "tall chat" => c.say("Tell me more", &[LONG; 14].join(" "), &[], &[]),
                    _ => {}
                }
                let (shape, bar) = c.bar(&mut state, &menu, if case == "tall chat" { 300.0 } else { 640.0 });
                assert_eq!(shape, bar, "{case}: the shape does not end as the bar that is drawn");
                assert_eq!((bar.0, bar.2, bar.1 + bar.3), (SIDE, 348.0, c.card.card_h), "{case}: the bar stands at the column's foot");
                // From the drawn picture: the bar fills every row of the shape's end box, and with
                // no chat above it nothing at all is drawn over the box.
                let (pic, top) = (c.picture(), (bar.1 * 2.0) as usize);
                assert!((top..pic.rows).all(|y| pic.pixel(pic.w / 2, y) == 255), "{case}: a row of the shape's end box is not filled");
                let above = (0..top).filter(|y| (0..pic.w).any(|x| pic.pixel(x, *y) > 0)).count();
                assert_eq!(above == 0, !matches!(case, "chips" | "tall chat"), "{case}: {above} drawn rows above the box");
                tall.push(bar.3);
            }
            assert_eq!((tall[0], tall[1], tall[4], tall[5]), (76.0, 183.0, 76.0, 76.0), "the plain bar and the settings page, with or without a chat");
            assert!(tall[2] > 76.0 && tall[3] > 76.0, "an open page or list is part of the bar: {tall:?}");
        });
        assert!(include_str!("../../app.rs").contains("seen: self.card.bar_box(bar, &self.ctrl.footer)"), "the app hands the grow the bar as drawn");
    }

    #[test]
    fn thumbs_show_under_the_last_finished_reply_only() {
        assert_eq!((thumbs_owner(&[], true, false), thumbs_owner(&[true, true], true, false)), (Some(0), Some(2)));
        assert_eq!(thumbs_owner(&[true, true], false, false), None, "a newer turn is still being answered");
        assert_eq!((thumbs_owner(&[true, true], false, true), thumbs_owner(&[true, false], false, true), thumbs_owner(&[], false, true)), (Some(1), None, None));
        autoreleasepool(|_| {
            let mut c = Column::new("dark");
            for (q, r) in [("One?", "First answer."), ("Two?", "Second answer."), ("Three?", "Third answer.")] { c.say(q, r, &[], &[]); }
            c.show(640.0, 0.0);
            let (backs, replies) = (c.named("thumbs-backing"), c.named("reply-bubble"));
            assert_eq!((c.card.report()["thumbs"].clone(), backs.len(), c.named("thumb-up").len(), c.named("thumb-down").len()), (json!([2]), 1, 1, 1));
            let (b, last) = (backs[0], replies[2]);
            assert!(b.0 == SIDE && b.1 >= last.1 + last.3 && b.2 < 80.0 && b.3 < 30.0, "the thumbs are not on a small backing under the last reply: {b:?}");
            assert_eq!(c.picture().at(b.0 + b.2 / 2.0, STRIP_H + b.1 + b.3 / 2.0), 255, "the thumbs backing is see-through");
            // A newer turn is being answered: no thumbs anywhere, not under the earlier replies either.
            c.keep();
            c.flow.open_query("Four?", None);
            c.show(640.0, 0.0);
            assert_eq!((c.card.report()["thumbs"].clone(), c.named("thumbs-backing").len(), c.named("thumb-up").len()), (json!([]), 0, 0), "while thinking");
            c.flow.open(0.0, &json!({ "query": "Four?" }), "Fourth answer, still being written out.", vec![], vec![], false);
            assert!(!c.flow.text_done);
            c.show(640.0, 0.0);
            assert_eq!((c.card.report()["thumbs"].clone(), c.named("thumbs-backing").len()), (json!([]), 0), "while replying");
            // Finished: the thumbs move under it.
            let turn = c.flow.take_turn();
            c.flow.restore_turn(turn);
            c.show(640.0, 0.0);
            let fourth = c.named("reply-bubble")[3];
            let backs = c.named("thumbs-backing");
            assert_eq!((c.card.report()["thumbs"].clone(), backs.len()), (json!([3]), 1));
            assert!(backs[0].1 >= fourth.1 + fourth.3);
        });
    }
}
