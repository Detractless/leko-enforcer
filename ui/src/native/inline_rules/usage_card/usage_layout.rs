//! The usage card's body: two pill groups on top (Today or 7 Days on the left, Websites or Apps
//! on the right), then the top five rows with their bars, the seven day strip on the week view,
//! and the active limits under a hairline. Plain rectangles only, so the geometry is tested
//! headless.

use super::usage_rows::{limit, pills, pills_width, row, strip, ROW_H};
use super::Usage;
use crate::native::inline_rules::card_shell::shell_layout::{Measure, Paint, Scene, BODY_PT, CARD_W, PAD_B, PAD_L, PAD_R, PAD_T, SMALL_PT};

const GAP: f64 = 12.0;
const PILL_ROW: f64 = 24.0;

/// The body under the hairline for `u`.
pub fn body(m: Measure, u: &Usage) -> Scene {
    let mut out = Scene::default();
    let mut y = PAD_T;
    let right = ["Websites", "Apps"];
    pills(m, &mut out, (PAD_L, y), &["Today", "7 Days"], u.week as usize, 0);
    let rx = CARD_W - PAD_R - pills_width(m, &right);
    pills(m, &mut out, (rx, y), &right, if u.sites { 0 } else { 1 }, 2);
    y += PILL_ROW + GAP;
    if !u.readable {
        out.h = y - GAP + PAD_B;
        return out;
    }
    if u.week { y += strip(m, &mut out, y, &u.days) + 4.0; }
    let rows = u.shown();
    if rows.is_empty() {
        let (_, th) = m(&u.empty_row, BODY_PT, 1.0e4);
        out.text((PAD_L, y + (ROW_H - th) / 2.0, CARD_W - PAD_L - PAD_R, th), &u.empty_row, BODY_PT, Paint::Muted, 1.0, false, false);
        y += ROW_H;
    }
    let most = rows.first().map_or(0, |r| r.seconds);
    for r in rows.iter().take(5) { y += row(m, &mut out, y, r, most); }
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
    out.h = y + PAD_B;
    out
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

    fn card(view: &str, scope: &str) -> Usage { parse(&event(view, scope)).expect("a usage card") }

    fn boxes<'a>(scene: &'a Scene, name: &str) -> Vec<&'a Piece> { scene.pieces.iter().filter(|p| matches!(p, Piece::Box { name: n, .. } if *n == name)).collect() }

    /// AC-005: the unified container and nothing but grays.
    #[test]
    fn usage_card_uses_the_unified_shell_and_grey_only() {
        let scene = compose(30.0, body(&fake, &card("today", "apps")));
        match &scene.pieces[0] {
            Piece::Box { r, name, fill, stroke, .. } => assert_eq!((r.2, *name, *fill, *stroke), (540.0, "rule-card", Paint::BotBubble, Paint::BotBorder)),
            other => panic!("the container comes first, not {other:?}"),
        }
        assert!(matches!(&scene.pieces[1], Piece::Line { paint: Paint::Hairline, .. }));
        for palette in [&DARK, &LIGHT] {
            for piece in &scene.pieces {
                let used: Vec<Paint> = match piece {
                    Piece::Box { fill, stroke, .. } => vec![*fill, *stroke],
                    Piece::Line { paint, .. } | Piece::Text { paint, .. } | Piece::Icon { paint, .. } | Piece::Mono { paint, .. } => vec![*paint],
                };
                for p in used {
                    let g = crate::native::inline_rules::card_shell::shell_layout::paint(palette, p);
                    assert!(g.level.is_finite() && (0.0..=1.0).contains(&g.level) && (0.0..=1.0).contains(&g.alpha), "{p:?} is a gray");
                }
            }
        }
        let (dark, light) = (crate::native::inline_rules::card_shell::shell_layout::paint(&DARK, Paint::Track), crate::native::inline_rules::card_shell::shell_layout::paint(&LIGHT, Paint::Track));
        assert_eq!(((dark.level * 255.0).round(), (light.level * 255.0).round()), (21.0, 250.0), "the bar track is #151515 and #FAFAFA");
        let pills: Vec<usize> = scene.hits.iter().filter_map(|(_, h)| if let Hit::Pill(i) = h { Some(*i) } else { None }).collect();
        assert_eq!(pills, [0, 1, 2, 3], "Today, 7 Days, Websites, Apps");
    }

    /// AC-006: a pill sends a pick and the answer swaps the view with no new turn.
    #[test]
    fn toggles_switch_in_place_without_a_new_turn() {
        let mut views = RuleViews::default();
        views.from_reply(&event("today", "apps"));
        assert!(matches!(views.view, View::Usage(_)));
        for (pill, id) in [(0, "view:today"), (1, "view:week"), (2, "scope:sites"), (3, "scope:apps")] {
            assert_eq!(views.click(Hit::Pill(pill)), Act::Send(pick_line("usage_card", id)));
        }
        let rev = views.rev;
        assert!(!views.in_place(&event("week", "apps")), "no in_place flag means a new turn");
        let mut flipped = event("week", "apps");
        flipped["in_place"] = serde_json::json!(true);
        assert!(views.in_place(&flipped));
        assert_eq!(views.rev, rev + 1, "the card redraws once");
        let View::Usage(now) = &views.view else { panic!("still a usage card") };
        assert!(now.week && !now.sites);
        assert_eq!(views.settle.as_ref().map(|s| s.text.as_str()), Some("Showed 7-day usage."));
        assert_eq!(views.prompt_text(""), "You've used your Mac for 10 hours over the last 7 days.", "the prompt follows the view");
    }

    /// AC-007: five rows, bars against the longest and right aligned monospaced times.
    #[test]
    fn today_view_draws_top_five_rows_with_monospaced_times() {
        let scene = body(&fake, &card("today", "apps"));
        assert_eq!(boxes(&scene, "usage-track").len(), 5, "six apps, only the top five");
        let times: Vec<&Piece> = scene.pieces.iter().filter(|p| matches!(p, Piece::Mono { .. })).collect();
        assert_eq!(times.len(), 5 + 2, "five times and the two limits");
        let widths: Vec<f64> = boxes(&scene, "usage-bar").iter().filter_map(|p| if let Piece::Box { r, .. } = p { Some(r.2) } else { None }).collect();
        let track = boxes(&scene, "usage-track").iter().find_map(|p| if let Piece::Box { r, .. } = p { Some(r.2) } else { None }).unwrap();
        assert_eq!(widths[0], track, "the longest row fills its track");
        assert!(widths.windows(2).all(|w| w[0] >= w[1]), "bars follow the order of the rows: {widths:?}");
        let names: Vec<&str> = scene.pieces.iter().filter_map(|p| match p { Piece::Text { text, wrap: false, r, .. } if r.2 == 150.0 => Some(text.as_str()), _ => None }).collect();
        assert_eq!(names, ["Vivaldi", "Xcode", "Slack", "Notes", "Mail"]);
        let sites = body(&fake, &card("today", "sites"));
        assert_eq!(boxes(&sites, "usage-track").len(), 2);
    }

    /// AC-008: seven bars, today in ink, the rest muted.
    #[test]
    fn seven_day_view_draws_seven_bars_with_today_in_ink() {
        let scene = body(&fake, &card("week", "apps"));
        let bars = boxes(&scene, "usage-day-bar");
        assert_eq!(bars.len(), 6, "six days with use draw a bar");
        let ink: Vec<Paint> = bars.iter().filter_map(|p| if let Piece::Box { fill, .. } = p { Some(*fill) } else { None }).collect();
        assert_eq!(ink.iter().filter(|p| **p == Paint::Ink).count(), 1, "only today is ink");
        assert_eq!(ink.last(), Some(&Paint::Ink), "today is the last day");
        assert_eq!(ink.iter().filter(|p| **p == Paint::Muted).count(), 5);
        let flat = scene.pieces.iter().filter(|p| matches!(p, Piece::Line { r, paint: Paint::Muted } if r.3 == 1.0)).count();
        assert_eq!(flat, 1, "the empty day is one pixel line");
        let labels = scene.pieces.iter().filter(|p| matches!(p, Piece::Text { text, .. } if ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"].contains(&text.as_str()))).count();
        assert_eq!(labels, 7, "every day has its name");
        assert_eq!(boxes(&scene, "usage-track").len(), 5, "the top five rows sit under the bars");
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
        assert!(boxes(&none, "usage-track").is_empty());
        let broken = body(&fake, &parse(&unreadable()).unwrap());
        assert!(boxes(&broken, "usage-track").is_empty() && boxes(&broken, "limit-track").is_empty(), "an unreadable card draws only the pills");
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
