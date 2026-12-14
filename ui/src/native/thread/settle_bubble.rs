//! The settle summary of an archived card turn and the outcome icon of a finished change. A voice
//! payload may carry `settle` `{icon, text}` (what the card collapses into once a newer turn
//! pushes it up) and `outcome` `{icon, text}` (the icon starts the agent bubble). Both are read
//! defensively: a broken one is dropped, so a normal bubble with no icon shows.

use super::turns::Turn;
use crate::native::inline_rules::card_shell::shell_layout::IconKind;
use crate::native::inline_rules::RuleViews;
use serde_json::Value;

/// The icon's side, the gap before the text, the bubble padding (v, h) and its corner radii.
pub const ICON: f64 = 12.5;
pub const GAP: f64 = 6.0;
pub const PAD: (f64, f64) = (7.0, 11.0);
pub const RADII: [f64; 4] = [10.5, 10.5, 10.5, 2.5];
pub const TEXT_PT: f64 = 12.0;

const SETTLE_ICONS: [&str; 6] = ["list", "apps", "edit", "trash", "check", "chart"];
const OUTCOME_ICONS: [&str; 4] = ["check", "trash", "plus", "x"];

/// The one-line summary an archived card turn shows in place of its card.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Settle {
    pub icon: String,
    pub text: String,
}

/// The icon a name draws, or None for a name this pill does not know.
pub fn kind(name: &str) -> Option<IconKind> {
    Some(match name {
        "list" => IconKind::List, "apps" => IconKind::Apps, "edit" => IconKind::Pencil, "trash" => IconKind::Trash,
        "check" => IconKind::Check, "plus" => IconKind::Plus, "x" => IconKind::X, "chart" => IconKind::Chart,
        _ => return None,
    })
}

fn pair(event: &Value, key: &str, icons: &[&str]) -> Option<Settle> {
    let o = event.get(key)?.as_object()?;
    let icon = o.get("icon")?.as_str()?;
    let text = o.get("text")?.as_str()?.trim();
    (icons.contains(&icon) && !text.is_empty()).then(|| Settle { icon: icon.to_string(), text: text.to_string() })
}

/// The settle summary of a payload; None when it has none or it is broken.
pub fn read(event: &Value) -> Option<Settle> { pair(event, "settle", &SETTLE_ICONS) }

/// The outcome icon of a payload (check, trash, plus or x); None when absent or unknown.
pub fn outcome_icon(event: &Value) -> Option<String> { pair(event, "outcome", &OUTCOME_ICONS).map(|o| o.icon) }

/// Fills an archived `turn` from the card it leaves: a settle replaces its words and table, an
/// outcome icon rides along. No settle leaves the turn as it is.
pub fn keep(turn: &mut Turn, rules: &RuleViews) {
    turn.icon = rules.outcome.clone();
    if let Some(s) = rules.settle.clone() {
        (turn.columns, turn.rows) = (Vec::new(), Vec::new());
        turn.settle = Some(s);
    }
}

/// The bubble's outer size for a text of `(tw, th)` with or without an icon.
pub fn box_size((tw, th): (f64, f64), icon: bool) -> (f64, f64) {
    let lead = if icon { ICON + GAP } else { 0.0 };
    (tw + lead + 2.0 * PAD.1 + 2.0, th.max(if icon { ICON } else { 0.0 }) + 2.0 * PAD.0 + 2.0)
}

#[cfg(target_os = "macos")]
pub use draw::draw_icon;

#[cfg(target_os = "macos")]
mod draw {
    use super::kind;
    use crate::native::inline_rules::card_shell::card_icons::placed;
    use crate::native::palette::Palette;
    use crate::native::pill_layers::{as_path, cg, lines, named, shape};
    use objc2::rc::Retained;
    use objc2_quartz_core::{kCALineCapRound, CALayer, CAShapeLayer};

    /// The icon `name` in a 12.5 px box at `(x, y)`, stroked in the palette's ink. An unknown
    /// name draws nothing.
    pub fn draw_icon(parent: &CALayer, name: &str, (x, y): (f64, f64), p: &Palette) -> Option<Retained<CAShapeLayer>> {
        let runs = placed(kind(name)?, (x, y, super::ICON, super::ICON));
        let refs: Vec<&[(f64, f64)]> = runs.iter().map(|r| r.as_slice()).collect();
        let layer = shape(parent);
        layer.setLineCap(unsafe { kCALineCapRound });
        layer.setLineWidth(1.3);
        layer.setFillColor(None);
        layer.setStrokeColor(Some(&cg(p.ink)));
        layer.setPath(Some(as_path(&lines(&refs))));
        named(&layer, &format!("bubble-icon-{name}"));
        Some(layer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::thread::Thread;
    use serde_json::json;

    fn card_event(settle: Value) -> Value { json!({ "text": "Pick a rule.", "settle": settle, "outcome": { "icon": "plus", "text": "Added" } }) }

    #[test]
    fn archived_card_turn_collapses_to_icon_and_summary_bubble() {
        let mut thread = Thread::default();
        thread.rules.from_reply(&card_event(json!({ "icon": "list", "text": "Showed 3 rules" })));
        let live = Turn { query: "show rules".into(), reply: "Pick a rule.".into(), columns: vec!["A".into()], rows: vec![vec!["x".into()]], ..Turn::default() };
        thread.archive(live);
        let t = thread.turns.last().expect("archived");
        assert_eq!(t.settle, Some(Settle { icon: "list".into(), text: "Showed 3 rules".into() }));
        assert_eq!((t.shown(), t.icon()), ("Showed 3 rules", Some("list")));
        assert!(t.rows.is_empty() && t.columns.is_empty());
        assert!(thread.rules.settle.is_none() && thread.rules.is_empty());
        // The icon takes room before the text: wider than a plain bubble by icon plus gap.
        let (plain, iconic) = (box_size((100.0, 15.0), false), box_size((100.0, 15.0), true));
        assert_eq!(iconic.0 - plain.0, ICON + GAP);
        assert_eq!((PAD, RADII), ((7.0, 11.0), [10.5, 10.5, 10.5, 2.5]));
    }

    #[test]
    fn a_broken_settle_leaves_a_normal_bubble_with_no_icon() {
        for bad in [json!("list"), json!({ "icon": "bogus", "text": "x" }), json!({ "icon": "list", "text": "  " }), json!({ "text": "x" })] {
            let mut thread = Thread::default();
            thread.rules.from_reply(&json!({ "text": "Hi", "settle": bad }));
            thread.archive(Turn { query: "q".into(), reply: "Hi".into(), ..Turn::default() });
            let t = thread.turns.last().expect("archived");
            assert_eq!((t.shown(), t.icon(), t.settle.is_none()), ("Hi", None, true));
        }
    }

    #[test]
    fn no_settle_archives_as_before() {
        let mut thread = Thread::default();
        thread.rules.from_reply(&json!({ "text": "Hi" }));
        thread.archive(Turn { query: "q".into(), reply: "Hi".into(), rows: vec![vec!["a".into()]], ..Turn::default() });
        let t = thread.turns.last().expect("archived");
        assert_eq!((t.shown(), t.rows.len(), t.settle.is_none()), ("Hi", 1, true));
    }
}
