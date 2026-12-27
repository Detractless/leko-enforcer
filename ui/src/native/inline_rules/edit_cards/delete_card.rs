//! The confirmation before a delete or a seal: the question is the prompt, a recessed box shows
//! what it is about, and the bar holds the two answers, so no row of buttons sits under the card.
//! One rule shows its Target and Schedule, several rules show one line each (at most four, then
//! a count of the rest), and a seal shows the rule, its Target and the Seal. Delete is red; Seal
//! is not, since it removes nothing. The buttons send the picks `no` and `yes` of the question.

use crate::native::footer::layout::cut;
use crate::native::inline_rules::card_shell::shell_layout::{bar, kv_row, Btn, Measure, Paint, Piece, Scene, CARD_W, PAD_L, PAD_R, PAD_T, SMALL_PT};
use crate::native::inline_rules::card_shell::names_list::{target_row, Names};
use crate::native::inline_rules::{pick_line, Act, Hit};
use serde_json::Value;

/// The most rules listed by name, whatever the payload holds.
const MAX_LINES: usize = 4;
/// The longest rule name a line shows in its label column.
const NAME_CHARS: usize = 24;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DeleteCard {
    pub name: String,
    pub target: String,
    pub schedule: String,
    pub names: Names,
    /// The question the two buttons answer.
    pub node: String,
    /// Several rules to delete, each a name and its target and schedule; empty for one rule.
    pub rules: Vec<(String, String)>,
    /// How many more rules go than the ones listed.
    pub more: u64,
    /// The seal in words; empty for a delete.
    pub seal: String,
}

fn text(v: &Value, key: &str) -> String { v.get(key).and_then(Value::as_str).unwrap_or("").to_string() }

/// The rules of a several-rules delete: a name and "target · schedule" each.
fn listed(d: &Value) -> Vec<(String, String)> {
    let rows = d.get("rules").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
    rows.iter()
        .map(|row| (text(row, "name"), [text(row, "target"), text(row, "schedule")].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" \u{b7} ")))
        .filter(|(name, _)| !name.is_empty())
        .collect()
}

/// The confirmation of a `seal_confirm` or `delete_confirm` payload. None when a seal has no
/// rule name, seal words or question, and when a delete names no rule at all.
pub fn parse(event: &Value) -> Option<DeleteCard> {
    if let Some(s) = event.get("seal_confirm").filter(|s| s.is_object()) {
        let card = DeleteCard { name: text(s, "name"), target: text(s, "target"), node: text(s, "node"), seal: text(s, "seal"), ..DeleteCard::default() };
        return (!card.name.is_empty() && !card.seal.is_empty() && !card.node.is_empty()).then_some(card);
    }
    let d = event.get("delete_confirm").filter(|d| d.is_object())?;
    let node = Some(text(d, "node")).filter(|node| !node.is_empty()).unwrap_or_else(|| "confirm_delete".to_string());
    let rules = listed(d);
    if !rules.is_empty() {
        // Rules past the fourth are counted with the rest.
        let more = d.get("more").and_then(Value::as_u64).unwrap_or(0) + rules.len().saturating_sub(MAX_LINES) as u64;
        return Some(DeleteCard { node, rules: rules.into_iter().take(MAX_LINES).collect(), more, ..DeleteCard::default() });
    }
    let card = DeleteCard { name: text(d, "name"), target: text(d, "target"), schedule: text(d, "schedule"), names: Names::read(d), node, ..DeleteCard::default() };
    (!card.name.is_empty()).then_some(card)
}

impl DeleteCard {
    pub fn click(&self, hit: Hit) -> Act {
        match hit {
            Hit::Bar(i) => Act::Send(pick_line(&self.node, if i == 0 { "no" } else { "yes" })),
            _ => Act::None,
        }
    }

    fn is_seal(&self) -> bool { !self.seal.is_empty() }
}

/// The rows inside the box, from `y` down. Returns the y under the last row.
fn rows(m: Measure, content: &mut Scene, card: &DeleteCard, mut y: f64, inner: f64) -> f64 {
    let x = PAD_L + 10.0;
    if !card.rules.is_empty() {
        for (name, detail) in &card.rules {
            y += kv_row(m, content, (x, y, inner), 96.0, &cut(name, NAME_CHARS), detail) + 8.0;
        }
        if card.more > 0 {
            let words = format!("and {} more", card.more);
            let h = m(&words, SMALL_PT, inner).1.max(16.0);
            content.text((x, y, inner, h), &words, SMALL_PT, Paint::Muted, 1.0, false, false);
            y += h + 8.0;
        }
        return y;
    }
    y += kv_row(m, content, (x, y, inner), 64.0, "Rule", &card.name) + 8.0;
    y += target_row(m, content, (x, y, inner), 64.0, &card.target, &card.names) + 8.0;
    let (label, value) = if card.is_seal() { ("Seal", &card.seal) } else { ("Schedule", &card.schedule) };
    y + kv_row(m, content, (x, y, inner), 64.0, label, value) + 8.0
}

/// The confirmation body, below the hairline.
pub fn body(m: Measure, card: &DeleteCard) -> Scene {
    let mut out = Scene::default();
    let w = CARD_W - PAD_L - PAD_R;
    let mut content = Scene::default();
    let y = rows(m, &mut content, card, PAD_T + 10.0, w - 20.0);
    let box_h = y - 8.0 + 10.0 - PAD_T;
    out.boxed((PAD_L, PAD_T, w, box_h), [8.0; 4], Paint::SearchFill, Paint::Border, 1.0, "delete-box");
    out.pieces.extend(content.pieces);
    out.hits.extend(content.hits);
    let yes = if card.is_seal() { "Seal" } else { "Delete" };
    let btns = [Btn { label: "Cancel".into(), primary: false, opacity: 1.0, hit: Hit::Bar(0) }, Btn { label: yes.into(), primary: false, opacity: 1.0, hit: Hit::Bar(1) }];
    let top = PAD_T + box_h;
    let before = out.pieces.len();
    out.h = top + bar(m, top, "", &btns, &mut out);
    if card.is_seal() { return out; }
    // The bar draws from the right, so its first box and first text are Delete.
    for piece in out.pieces[before..].iter_mut().take(2) {
        match piece {
            Piece::Box { stroke, .. } => *stroke = Paint::Danger,
            Piece::Text { paint, .. } => *paint = Paint::Danger,
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::inline_rules::card_shell::shell_layout::{fake, Piece};
    use serde_json::json;

    /// AC-010: two buttons, Cancel and a red Delete; the rule's name is on the card, not a button.
    #[test]
    fn the_delete_card_has_cancel_and_a_red_delete() {
        let card = parse(&json!({ "delete_confirm": { "name": "News", "target": "Websites: news.com", "schedule": "Always On" } })).unwrap();
        let scene = body(&fake, &card);
        let words: Vec<&str> = scene.pieces.iter().filter_map(|p| match p { Piece::Text { text, .. } => Some(text.as_str()), _ => None }).collect();
        assert!(words.contains(&"News") && words.contains(&"Rule"), "the rule's name is on the card: {words:?}");
        assert!(!words.iter().any(|w| w.starts_with("Delete ")), "no button carries the name: {words:?}");
        // Each button is its box followed by its words.
        let buttons: Vec<(&str, Paint, Paint)> = scene.pieces.windows(2).filter_map(|p| match p {
            [Piece::Box { name: "bar-button", stroke, .. }, Piece::Text { text, paint, .. }] => Some((text.as_str(), *stroke, *paint)),
            _ => None,
        }).collect();
        assert_eq!(buttons, [("Delete", Paint::Danger, Paint::Danger), ("Cancel", Paint::CloseBorder, Paint::Ink)], "only Delete is red");
        assert_eq!(scene.hits.iter().filter(|(_, h)| matches!(h, Hit::Bar(_))).count(), 2);
    }

    #[test]
    fn confirmation_shows_the_rule_and_sends_no_or_yes() {
        let card = parse(&json!({ "delete_confirm": { "name": "News", "target": "Websites: news.com", "schedule": "Always On" } })).unwrap();
        let scene = body(&fake, &card);
        let words: Vec<&str> = scene.pieces.iter().filter_map(|p| match p { Piece::Text { text, .. } => Some(text.as_str()), _ => None }).collect();
        for want in ["Target", "Websites: news.com", "Schedule", "Always On", "Cancel", "Delete"] { assert!(words.contains(&want), "{want} in {words:?}"); }
        assert!(scene.pieces.iter().any(|p| matches!(p, Piece::Box { name: "delete-box", .. })));
        assert_eq!(card.click(Hit::Bar(0)), Act::Send(r#"{"action":"footer_pick","id":"no","node":"confirm_delete"}"#.into()));
        assert_eq!(card.click(Hit::Bar(1)), Act::Send(r#"{"action":"footer_pick","id":"yes","node":"confirm_delete"}"#.into()));
        assert!(parse(&json!({ "delete_confirm": { "target": "x" } })).is_none());
    }

    fn words(scene: &Scene) -> Vec<String> {
        scene.pieces.iter().filter_map(|p| match p { Piece::Text { text, .. } => Some(text.clone()), _ => None }).collect()
    }

    fn rule(n: usize) -> Value { json!({ "name": format!("Rule {n}"), "target": format!("site{n}.com"), "schedule": "Always On" }) }

    #[test]
    fn several_rules_show_one_line_each_then_a_count_and_answer_their_own_question() {
        let four: Vec<Value> = (1..=4).map(rule).collect();
        let card = parse(&json!({ "delete_confirm": { "node": "confirm_delete_all", "rules": four, "more": 2 } })).unwrap();
        let scene = body(&fake, &card);
        let said = words(&scene);
        for want in ["Rule 1", "site1.com \u{b7} Always On", "Rule 4", "and 2 more", "Cancel", "Delete"] { assert!(said.contains(&want.to_string()), "{want} in {said:?}"); }
        assert!(scene.pieces.iter().any(|p| matches!(p, Piece::Text { text, paint: Paint::Danger, .. } if text == "Delete")), "Delete is red");
        assert_eq!(card.click(Hit::Bar(0)), Act::Send(r#"{"action":"footer_pick","id":"no","node":"confirm_delete_all"}"#.into()));
        assert_eq!(card.click(Hit::Bar(1)), Act::Send(r#"{"action":"footer_pick","id":"yes","node":"confirm_delete_all"}"#.into()));

        // Two picked rules: no count line. Six rules in the payload: still four lines, and the rest counted.
        let two = parse(&json!({ "delete_confirm": { "node": "confirm_delete_picked", "rules": [rule(1), rule(2)], "more": 0 } })).unwrap();
        assert!(!words(&body(&fake, &two)).iter().any(|w| w.ends_with(" more")));
        assert_eq!(two.click(Hit::Bar(1)), Act::Send(r#"{"action":"footer_pick","id":"yes","node":"confirm_delete_picked"}"#.into()));
        let six = parse(&json!({ "delete_confirm": { "node": "confirm_delete_all", "rules": (1..=6).map(rule).collect::<Vec<_>>() } })).unwrap();
        assert_eq!((six.rules.len(), six.more), (4, 2), "the card cannot keep growing");
        assert!(body(&fake, &six).h <= scene.h, "six rules are no taller than four and a count");
    }

    #[test]
    fn the_seal_card_shows_the_rule_and_the_seal_with_a_plain_seal_button() {
        let card = parse(&json!({ "seal_confirm": { "node": "confirm_seal_until", "name": "News", "target": "news.com", "seal": "Until 3:42 PM" } })).unwrap();
        let scene = body(&fake, &card);
        let said = words(&scene);
        for want in ["Rule", "News", "Target", "news.com", "Seal", "Until 3:42 PM", "Cancel"] { assert!(said.contains(&want.to_string()), "{want} in {said:?}"); }
        assert!(!said.contains(&"Delete".to_string()) && !said.contains(&"Schedule".to_string()), "{said:?}");
        assert!(!scene.pieces.iter().any(|p| matches!(p, Piece::Text { paint: Paint::Danger, .. } | Piece::Box { stroke: Paint::Danger, .. })), "nothing on a seal card is red");
        assert_eq!(scene.hits.iter().filter(|(_, h)| matches!(h, Hit::Bar(_))).count(), 2);
        assert_eq!(card.click(Hit::Bar(0)), Act::Send(r#"{"action":"footer_pick","id":"no","node":"confirm_seal_until"}"#.into()));
        assert_eq!(card.click(Hit::Bar(1)), Act::Send(r#"{"action":"footer_pick","id":"yes","node":"confirm_seal_until"}"#.into()));
        for broken in [json!({ "name": "News", "seal": "x" }), json!({ "node": "confirm_seal_until", "name": "News" }), json!({ "node": "n", "seal": "x" })] {
            assert!(parse(&json!({ "seal_confirm": broken })).is_none());
        }
    }

    /// The card holds the answers, so the footer shows no row of buttons under it.
    #[test]
    fn a_confirmation_card_leaves_no_button_row_under_it() {
        use crate::native::footer::mode::FooterState;
        use crate::native::inline_rules::RuleViews;
        let footer = json!({ "node": "confirm_seal_countdown", "options": [{ "id": "yes", "label": "Yes", "mode": "select" }, { "id": "no", "label": "No", "mode": "select" }] });
        for card in [json!({ "seal_confirm": { "node": "confirm_seal_countdown", "name": "News", "target": "news.com", "seal": "10 minute countdown" } }), json!({ "delete_confirm": { "node": "confirm_delete_all", "rules": [rule(1)] } })] {
            let mut event = card;
            event["footer"] = footer.clone();
            let (mut views, mut state) = (RuleViews::default(), FooterState::default());
            state.on_reply(&event);
            assert_eq!(state.options().len(), 2, "without a card the two answers are buttons");
            views.from_reply(&event);
            views.trim_footer(&mut state);
            assert!(state.options().is_empty(), "the card holds the answers");
        }
    }
}
