//! The usage card's body: the wide Websites or Apps switch over the list, the ring with its
//! caption under the list, a bar per day under a hairline when the period is more than one
//! day, and the active limits under another. The list keeps the height of the longest one, so a
//! pick never moves what is below. Plain pieces only, so the geometry is tested headless.

use super::usage_rows::{day_bars, limit, ring, row, switch, LIST_W, RING, ROW_H};
use super::Usage;
use crate::native::inline_rules::card_shell::shell_layout::{Measure, Paint, Scene, BODY_PT, CARD_W, PAD_B, PAD_L, PAD_R, PAD_T, SMALL_PT};

const GAP: f64 = 12.0;
/// The ring's centre line: the middle of the card, under the list.
const RING_X: f64 = CARD_W / 2.0;

/// The body under the hairline for `u`.
pub fn body(m: Measure, u: &Usage) -> Scene {
    let mut out = Scene::default();
    let top = PAD_T;
    let mut y = top + switch(m, &mut out, top, &u.scopes, if u.sites { 0 } else { 1 });
    if !u.readable {
        out.h = y + PAD_B;
        return out;
    }
    y += 8.0;
    let (rows, span) = (u.shown(), u.span());
    if rows.is_empty() {
        let (_, th) = m(&span.empty, BODY_PT, 1.0e4);
        out.text((PAD_L + 8.0, y + (ROW_H - th) / 2.0, LIST_W - 16.0, th), &span.empty, BODY_PT, Paint::Muted, 1.0, false, false);
    }
    for (i, r) in rows.iter().enumerate() { row(m, &mut out, y + ROW_H * i as f64, i, r); }
    let mut block = y - top + ROW_H * u.most_rows() as f64;
    // A period with no use at all has nothing to put in a ring. The ring sits under the list.
    if u.all.rows.iter().any(|list| !list.is_empty()) {
        let ring_h = 2.0 * RING.1 + 8.0 + m("0", SMALL_PT, 1.0e4).1;
        ring(m, &mut out, (RING_X, top + block + GAP + RING.1), rows, &span.captions[u.sites as usize]);
        block += GAP + ring_h;
    }
    y = top + block;
    if !u.days.is_empty() {
        y += GAP;
        out.line((0.0, y, CARD_W, 1.0), Paint::Hairline);
        y += 1.0 + GAP;
        y += day_bars(m, &mut out, y, u);
    }
    if !u.limits.is_empty() {
        y += GAP - 2.0;
        out.line((0.0, y, CARD_W, 1.0), Paint::Hairline);
        y += 1.0 + GAP;
        let (_, th) = m(&u.limits_title, SMALL_PT, 1.0e4);
        out.text((PAD_L, y, CARD_W - PAD_L - PAD_R, th), &u.limits_title, SMALL_PT, Paint::Muted, 1.0, false, false);
        y += th + 8.0;
        for held in &u.limits { y += limit(m, &mut out, y, held); }
        y -= 10.0;
    }
    if !u.note.is_empty() { y += note(m, &mut out, y, &u.note); }
    out.h = y + PAD_B;
    out
}

/// The smallest size the note shrinks to when its words are too wide for one line.
const NOTE_MIN_PT: f64 = 9.0;

/// The size the note is drawn at: the small size, shrunk by half points until its one line fits `w`.
fn note_pt(m: Measure, text: &str, w: f64) -> f64 {
    let mut pt = SMALL_PT;
    while pt > NOTE_MIN_PT && m(text, pt, 1.0e4).0 > w { pt -= 0.5; }
    pt
}

/// The note under the card's last section: one muted line that never wraps and never runs out of
/// the card. The height it adds is one small line and the gap above it, whatever size it is drawn at.
fn note(m: Measure, out: &mut Scene, y: f64, text: &str) -> f64 {
    let (w, line) = (CARD_W - PAD_L - PAD_R, m("0", SMALL_PT, 1.0e4).1);
    let y = y + GAP;
    let pt = note_pt(m, text, w);
    let (_, th) = m(text, pt, 1.0e4);
    out.text((PAD_L, y + (line - th) / 2.0, w, th), text, pt, Paint::Muted, 1.0, false, false);
    GAP + line
}

#[cfg(test)]
mod tests {
    use super::super::usage_fixtures::{empty, event, unreadable};
    use super::super::{parse, Usage};
    use super::*;
    use crate::native::inline_rules::card_shell::shell_layout::{compose, fake, Piece};
    use crate::native::inline_rules::{pick_line, Act, Hit, RuleViews, View};
    use crate::native::palette::{DARK, LIGHT};
    use crate::native::thread::turns::Turn;
    use crate::native::thread::Thread;

    fn card(period: &str, scope: &str) -> Usage { parse(&event(period, scope)).expect("a usage card") }

    fn boxes<'a>(scene: &'a Scene, name: &str) -> Vec<&'a Piece> { scene.pieces.iter().filter(|p| matches!(p, Piece::Box { name: n, .. } if *n == name)).collect() }

    fn fills(scene: &Scene, name: &str) -> Vec<Paint> { boxes(scene, name).iter().filter_map(|p| if let Piece::Box { fill, .. } = p { Some(*fill) } else { None }).collect() }

    fn texts(scene: &Scene) -> Vec<(&str, Paint)> { scene.pieces.iter().filter_map(|p| if let Piece::Text { text, paint, .. } = p { Some((text.as_str(), *paint)) } else { None }).collect() }

    fn slices(scene: &Scene) -> Vec<((f64, f64), Paint)> { scene.pieces.iter().filter_map(|p| if let Piece::Slice { turn, paint, name: "usage-slice", .. } = p { Some((*turn, *paint)) } else { None }).collect() }

    fn pills(scene: &Scene) -> Vec<usize> { scene.hits.iter().filter_map(|(_, h)| if let Hit::Pill(i) = h { Some(*i) } else { None }).collect() }

    /// AC-005: the unified container and nothing but grays.
    #[test]
    fn usage_card_uses_the_unified_shell_and_grey_only() {
        let scene = compose(30.0, body(&fake, &card("week", "apps")));
        match &scene.pieces[0] {
            Piece::Box { r, name, fill, stroke, .. } => assert_eq!((r.2, *name, *fill, *stroke), (348.0, "rule-card", Paint::BotBubble, Paint::BotBorder)),
            other => panic!("the container comes first, not {other:?}"),
        }
        assert!(matches!(&scene.pieces[1], Piece::Line { paint: Paint::Hairline, .. }));
        for palette in [&DARK, &LIGHT] {
            for piece in &scene.pieces {
                let used: Vec<Paint> = match piece {
                    Piece::Box { fill, stroke, .. } => vec![*fill, *stroke],
                    Piece::Line { paint, .. } | Piece::Text { paint, .. } | Piece::Icon { paint, .. } | Piece::Mono { paint, .. } | Piece::Strong { paint, .. } | Piece::Dots { paint, .. } | Piece::Slice { paint, .. } => vec![*paint],
                };
                for p in used {
                    let g = crate::native::inline_rules::card_shell::shell_layout::paint(palette, p);
                    assert!(g.level.is_finite() && (0.0..=1.0).contains(&g.level) && (0.0..=1.0).contains(&g.alpha), "{p:?} is a gray");
                }
            }
        }
        let (dark, light) = (crate::native::inline_rules::card_shell::shell_layout::paint(&DARK, Paint::Track), crate::native::inline_rules::card_shell::shell_layout::paint(&LIGHT, Paint::Track));
        assert_eq!(((dark.level * 255.0).round(), (light.level * 255.0).round()), (21.0, 250.0), "the bar track is #151515 and #FAFAFA");
        // One flat switch: a trough and a thumb with no outline, and no chip for the days.
        assert_eq!((fills(&scene, "usage-switch"), fills(&scene, "usage-switch-on")), (vec![Paint::Step(8)], vec![Paint::Knob]));
        assert!(scene.pieces.iter().all(|p| !matches!(p, Piece::Box { name, stroke, .. } if name.starts_with("usage-") && *stroke != Paint::Clear)), "nothing on the card is outlined");
        let shell = crate::native::inline_rules::card_shell::shell_layout::paint;
        assert_eq!((shell(&LIGHT, Paint::Knob), shell(&DARK, Paint::Knob).alpha), (LIGHT.fill, 0.18));
        assert_eq!(pills(&body(&fake, &card("today", "apps"))), [0, 1], "Websites and Apps: the days come from the question");
    }

    /// AC-006: a pick sends one line and the answer swaps the card with no new turn.
    #[test]
    fn toggles_switch_in_place_without_a_new_turn() {
        let mut views = RuleViews::default();
        views.from_reply(&event("week", "apps"));
        assert!(matches!(views.view, View::Usage(_)));
        for (pill, id) in [(0, "scope:sites"), (1, "scope:apps"), (2, "day:all"), (3, "day:0"), (9, "day:6")] {
            assert_eq!(views.click(Hit::Pill(pill)), Act::Send(pick_line("usage_card", id)));
        }
        assert_eq!(views.click(Hit::Pill(10)), Act::None, "there is no eighth day");
        let rev = views.rev;
        assert!(!views.in_place(&event("week", "sites")), "no in_place flag means a new turn");
        let mut picked = event("week", "sites");
        picked["in_place"] = serde_json::json!(true);
        picked["usage_card"]["day"] = serde_json::json!(5);
        assert!(views.in_place(&picked));
        assert_eq!(views.rev, rev + 1, "the card redraws once");
        let View::Usage(now) = &views.view else { panic!("still a usage card") };
        assert_eq!((now.sites, now.day), (true, Some(5)));
        assert_eq!(views.click(Hit::Pill(8)), Act::Send(pick_line("usage_card", "day:all")), "the picked bar again shows every day");
        assert_eq!(views.settle.as_ref().map(|s| s.text.as_str()), Some("Showed 7-day usage."));
        assert_eq!(views.prompt_text(""), "You've used your Mac for 6 hours & 5 minutes on December 9.", "the sentence follows the pick");
        assert_eq!(views.prompt_parts().map(|parts| parts[1].as_str()), Some("6 hours & 5 minutes"), "the time is set apart, to be drawn bold");
        // Every pick of one card is the same height, so nothing under it jumps.
        let whole = card("week", "apps");
        let tall = body(&fake, &whole).h;
        for (sites, day) in [(true, None), (false, Some(2)), (true, Some(2)), (false, Some(5)), (true, Some(6))] {
            assert_eq!(body(&fake, &Usage { sites, day, ..whole.clone() }).h, tall, "sites {sites}, day {day:?}");
        }
    }

    /// AC-007: the top five rows and the row of the rest, with right aligned monospaced times.
    #[test]
    fn today_view_draws_top_five_rows_with_monospaced_times() {
        let scene = body(&fake, &card("today", "apps"));
        let steps = [Paint::Step(92), Paint::Step(78), Paint::Step(65), Paint::Step(55), Paint::Step(46), Paint::Step(24)];
        assert_eq!(fills(&scene, "usage-dot"), steps, "five apps darkest first, then the palest for the rest");
        let times: Vec<&str> = scene.pieces.iter().filter_map(|p| if let Piece::Mono { text, .. } = p { Some(text.as_str()) } else { None }).collect();
        assert_eq!(times, ["4h 0m", "3h 26m", "2h 53m", "2h 20m", "1h 46m", "1h 13m", "18/30m", "3/5 opens"], "short times, then the two limits");
        let names: Vec<&str> = texts(&scene).iter().map(|t| t.0).filter(|t| ["Vivaldi", "Xcode", "Slack", "Notes", "Mail", "2 other apps"].contains(t)).collect();
        assert_eq!(names, ["Vivaldi", "Xcode", "Slack", "Notes", "Mail", "2 other apps"]);
        // The ring: one slice per row in the row's gray, all the way round.
        let ring = slices(&scene);
        assert_eq!(ring.iter().map(|s| s.1).collect::<Vec<_>>(), steps);
        assert!(ring[0].0 .0 == 0.0 && (ring[5].0 .1 - 1.0).abs() < 1.0e-9 && ring.windows(2).all(|w| w[0].0 .1 == w[1].0 .0), "{ring:?}");
        assert!(texts(&scene).contains(&("10h 0m in apps", Paint::Muted)), "the caption sits under the ring");
        // The pointer: a row and its slice share a key, a hidden box lights the row and the tip
        // tells the name, the time with its share and how often it came up.
        assert_eq!((scene.zones.len(), scene.marks.iter().filter(|m| m.glow).count(), scene.marks.iter().filter(|m| !m.glow).count()), (12, 6, 6));
        assert!(scene.marks.iter().all(|m| matches!(&scene.pieces[m.piece], Piece::Box { name: "usage-row-glow", opacity, .. } if *opacity == 0.0) == m.glow));
        assert!(scene.marks.iter().all(|m| m.glow || matches!(&scene.pieces[m.piece], Piece::Slice { .. })));
        assert_eq!(scene.zones.iter().filter(|z| z.key == 0).map(|z| z.tip.clone()).collect::<Vec<_>>(), vec![["Vivaldi".to_string(), "4h 0m · 25%\nswitched to 3 times".to_string()]; 2]);
        assert!(boxes(&scene, "usage-day-bar").is_empty() && !texts(&scene).iter().any(|t| t.0 == "Screen time by day"), "one day has no day bars");
        let sites = body(&fake, &card("today", "sites"));
        assert_eq!((boxes(&sites, "usage-dot").len(), slices(&sites).len()), (2, 2));
        assert!(texts(&sites).contains(&("6h 50m on websites", Paint::Muted)));
    }

    /// AC-008: a bar per day with its date, today's date in ink and a picked day's bar in ink.
    #[test]
    fn seven_day_view_draws_seven_bars_with_today_in_ink() {
        let whole = card("week", "apps");
        let scene = body(&fake, &whole);
        assert_eq!(fills(&scene, "usage-day-bar"), [Paint::Step(24); 6], "six days with use draw a pale bar");
        let flat = scene.pieces.iter().filter(|p| matches!(p, Piece::Line { r, paint: Paint::Step(24) } if r.3 == 1.0)).count();
        assert_eq!(flat, 1, "the empty day is one pixel line");
        let dates: Vec<(&str, Paint)> = texts(&scene).into_iter().filter(|t| t.0.starts_with("Dec ")).collect();
        assert_eq!(dates.len(), 7, "every day has its date");
        assert_eq!(dates.iter().filter(|t| t.1 == Paint::Ink).collect::<Vec<_>>(), [&("Dec 10", Paint::Ink)], "only today's date is ink");
        assert!(texts(&scene).contains(&("Screen time by day", Paint::Muted)) && !texts(&scene).iter().any(|t| t.0 == "Show all 7 days"));
        assert_eq!(pills(&scene), [0, 1, 3, 4, 5, 6, 7, 8, 9], "the switch, then one pick per day");
        assert_eq!(scene.zones.last().map(|z| (z.tip.clone(), scene.marks.iter().any(|m| m.key == z.key))), Some((["Dec 10".to_string(), "7h 5m".to_string()], false)), "a day tells its time and dims nothing");
        // A picked day: its bar goes dark, its rows and sentence show, and a link leads back.
        let picked = Usage { day: Some(5), ..whole.clone() };
        let scene = body(&fake, &picked);
        assert_eq!(fills(&scene, "usage-day-bar"), [Paint::Step(24), Paint::Step(24), Paint::Step(24), Paint::Step(24), Paint::Ink, Paint::Step(24)]);
        assert!(texts(&scene).contains(&("Show all 7 days", Paint::Ink)) && pills(&scene).contains(&2));
        assert_eq!((boxes(&scene, "usage-dot").len(), picked.takeaway()), (2, "You've used your Mac for 6 hours & 5 minutes on December 9."));
        let gone = body(&fake, &Usage { day: Some(2), ..whole.clone() });
        assert!(texts(&gone).contains(&("No usage on December 6.", Paint::Muted)) && boxes(&gone, "usage-dot").is_empty() && slices(&gone).is_empty());
        assert!(gone.pieces.iter().any(|p| matches!(p, Piece::Slice { name: "usage-ring-empty", .. })), "a day with no use keeps a pale ring");
        // Many days: the dates thin out and the last day keeps its own.
        let week = whole.days.clone();
        let long = body(&fake, &Usage { days: (0..30).map(|i| week[i % 7].clone()).collect(), ..whole });
        let dates: Vec<&Piece> = long.pieces.iter().filter(|p| matches!(p, Piece::Text { text, .. } if text.starts_with("Dec "))).collect();
        assert_eq!((dates.len(), fills(&long, "usage-day-bar").len() + 4), (8, 30));
        assert!(dates.iter().all(|p| matches!(p, Piece::Text { r, .. } if r.0 >= 14.0 && r.0 + r.2 <= 334.0 + 0.01)), "dates stay inside the padding");
    }

    /// AC-020: the card is 316 wide, the ring sits under the list, and the bars, limits and
    /// tooltip areas lie inside it.
    #[test]
    fn the_usage_card_fits_316_points_with_the_ring_under_the_list() {
        use crate::corner_column::CONTENT_W;
        use crate::native::inline_rules::card_shell::shell_layout::{Area, R};
        let scene = compose(30.0, body(&fake, &card("week", "apps")));
        let inside = |r: R| r.0 >= -0.01 && r.0 + r.2 <= CONTENT_W + 0.01;
        for piece in &scene.pieces {
            match piece {
                Piece::Box { r, .. } | Piece::Line { r, .. } | Piece::Text { r, .. } | Piece::Icon { r, .. } | Piece::Mono { r, .. } | Piece::Strong { r, .. } | Piece::Dots { r, .. } => assert!(inside(*r), "{r:?} leaves the card"),
                Piece::Slice { c, radii, .. } => assert!(c.0 - radii.1 >= 0.0 && c.0 + radii.1 <= CONTENT_W, "the ring stays inside"),
            }
        }
        assert!(scene.hits.iter().all(|(r, _)| inside(*r)), "every hit lies inside the card");
        for z in &scene.zones {
            match z.area {
                Area::Rect(r) => assert!(inside(r)),
                Area::Ring { c, radii, .. } => assert!(c.0 - radii.1 >= 0.0 && c.0 + radii.1 <= CONTENT_W),
            }
        }
        // The ring is centred on the card, not at 418, and starts below the last list row.
        let centres: Vec<(f64, f64)> = scene.pieces.iter().filter_map(|p| if let Piece::Slice { c, name: "usage-slice", .. } = p { Some(*c) } else { None }).collect();
        assert!(!centres.is_empty() && centres.iter().all(|c| c.0 == CONTENT_W / 2.0), "{centres:?}");
        let dots: Vec<f64> = scene.pieces.iter().filter_map(|p| if let Piece::Box { r, name: "usage-row-glow", .. } = p { Some(r.1 + r.3) } else { None }).collect();
        let list_bottom = dots.iter().cloned().fold(0.0, f64::max);
        assert!(centres[0].1 - RING.1 > list_bottom, "the ring starts under the list: {} vs {list_bottom}", centres[0].1 - RING.1);
        // Seven bars and the two limit rows, all inside.
        assert_eq!(boxes(&scene, "usage-day-bar").len() + scene.pieces.iter().filter(|p| matches!(p, Piece::Line { r, paint: Paint::Step(24) } if r.3 == 1.0)).count(), 7);
        assert_eq!(boxes(&scene, "limit-track").len(), 2);
    }

    /// AC-009: one bar per limit rule, none when there are no limits.
    #[test]
    fn limits_section_shows_one_bar_per_limit_rule() {
        let scene = body(&fake, &card("today", "apps"));
        assert_eq!(boxes(&scene, "limit-track").len(), 2);
        assert!(scene.pieces.iter().any(|p| matches!(p, Piece::Text { text, .. } if text == "Active Limits")));
        let texts: Vec<&str> = scene.pieces.iter().filter_map(|p| if let Piece::Mono { text, .. } = p { Some(text.as_str()) } else { None }).collect();
        assert!(texts.contains(&"18/30m") && texts.contains(&"3/5 opens"), "{texts:?}");
        let none = body(&fake, &parse(&empty()).unwrap());
        assert!(boxes(&none, "limit-track").is_empty() && !none.pieces.iter().any(|p| matches!(p, Piece::Text { text, .. } if text == "Active Limits")));
        assert!(none.pieces.iter().any(|p| matches!(p, Piece::Text { text, .. } if text == "No usage yet today.")), "the empty state is one muted row");
        assert!(boxes(&none, "usage-dot").is_empty() && !none.pieces.iter().any(|p| matches!(p, Piece::Slice { .. })), "no use at all draws no ring");
        let broken = body(&fake, &parse(&unreadable()).unwrap());
        assert!(broken.pieces.iter().all(|p| matches!(p, Piece::Text { .. } | Piece::Box { name: "usage-switch" | "usage-switch-on", .. })), "an unreadable card draws only the switch");
    }

    /// A site-recording note is one line that fits, and adds one line of height to the card.
    #[test]
    fn the_note_is_one_line_that_fits_and_adds_one_line_of_height() {
        let plain = card("week", "apps");
        let base = body(&fake, &plain).h;
        let line = fake("0", SMALL_PT, 1.0e4).1;
        let width = CARD_W - PAD_L - PAD_R;
        for words in ["Site time is not recorded in Vivaldi.", "Site time is not recorded in Vivaldi and Chrome and Firefox."] {
            let noted = Usage { note: words.to_string(), ..plain.clone() };
            let scene = body(&fake, &noted);
            assert_eq!(scene.h, base + GAP + line, "one line and its gap, no more: {words}");
            let found: Vec<&Piece> = scene.pieces.iter().filter(|p| matches!(p, Piece::Text { text, .. } if text == words)).collect();
            assert_eq!(found.len(), 1, "the note is drawn once");
            let Piece::Text { r, pt, wrap, .. } = found[0] else { unreachable!() };
            let (natural, height) = fake(words, *pt, 1.0e4);
            assert!(!*wrap && natural <= width && r.2 == width && r.0 >= PAD_L && r.0 + r.2 <= CARD_W - PAD_R, "{words} fits inside the padding at {pt} pt");
            assert!(*pt <= SMALL_PT && *pt >= NOTE_MIN_PT && height <= line, "it only shrinks, never below {NOTE_MIN_PT} pt");
            // Every pick of the card keeps the same added height.
            for (sites, day) in [(true, None), (false, Some(2)), (true, Some(6))] {
                assert_eq!(body(&fake, &Usage { sites, day, ..noted.clone() }).h, base + GAP + line, "sites {sites}, day {day:?}");
            }
        }
        let long = card("week", "apps");
        assert_eq!(body(&fake, &Usage { note: String::new(), ..long }).h, base, "no note adds nothing");
        assert_eq!(body(&fake, &parse(&unreadable()).unwrap()).h, body(&fake, &Usage { note: "x".into(), ..parse(&unreadable()).unwrap() }).h, "an unreadable card keeps its own note and adds none");
    }

    /// AC-011: an archived usage turn is a chart icon and the period text.
    #[test]
    fn archived_usage_turn_settles_to_chart_icon_and_period_text() {
        for (view, text) in [("today", "Showed today's usage."), ("week", "Showed 7-day usage.")] {
            let mut thread = Thread::default();
            thread.rules.from_reply(&event(view, "apps"));
            thread.archive(Turn { query: "show my usage".into(), reply: "ok".into(), ..Turn::default() });
            let t = thread.turns.last().expect("archived");
            assert_eq!((t.shown(), t.icon()), (text, Some("chart")));
            assert!(thread.rules.is_empty());
        }
        let mut thread = Thread::default();
        thread.rules.from_reply(&event("today", "apps"));
        let mut flipped = event("week", "apps");
        flipped["in_place"] = serde_json::json!(true);
        assert!(thread.rules.in_place(&flipped));
        thread.archive(Turn { query: "show my usage".into(), reply: "ok".into(), ..Turn::default() });
        assert_eq!(thread.turns.last().map(|t| t.shown()), Some("Showed 7-day usage."), "the text follows the view at archive time");
    }
}
