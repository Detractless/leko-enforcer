//! The delete confirmation: the question is the prompt, a recessed box shows the rule's Target and
//! Schedule, and the bar offers Cancel and a red "Delete". The two buttons send the
//! `confirm_delete` picks `no` and `yes`.

use crate::native::inline_rules::card_shell::shell_layout::{bar, kv_row, Btn, Measure, Paint, Piece, Scene, CARD_W, PAD_L, PAD_R, PAD_T};
use crate::native::inline_rules::card_shell::names_list::{target_row, Names};
use crate::native::inline_rules::{pick_line, Act, Hit};
use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DeleteCard { pub name: String, pub target: String, pub schedule: String, pub names: Names }

fn text(v: &Value, key: &str) -> String { v.get(key).and_then(Value::as_str).unwrap_or("").to_string() }

/// The confirmation of a `delete_confirm` payload; None when it has no name.
pub fn parse(event: &Value) -> Option<DeleteCard> {
    let d = event.get("delete_confirm").filter(|d| d.is_object())?;
    let card = DeleteCard { name: text(d, "name"), target: text(d, "target"), schedule: text(d, "schedule"), names: Names::read(d) };
    (!card.name.is_empty()).then_some(card)
}

impl DeleteCard {
    pub fn click(&self, hit: Hit) -> Act {
        match hit {
            Hit::Bar(i) => Act::Send(pick_line("confirm_delete", if i == 0 { "no" } else { "yes" })),
            _ => Act::None,
        }
    }
}

/// The delete body, below the hairline.
pub fn body(m: Measure, card: &DeleteCard) -> Scene {
    let mut out = Scene::default();
    let w = CARD_W - PAD_L - PAD_R;
    let inner = w - 20.0;
    let mut y = PAD_T + 10.0;
    let mut content = Scene::default();
    y += kv_row(m, &mut content, (PAD_L + 10.0, y, inner), 64.0, "Rule", &card.name) + 8.0;
    y += target_row(m, &mut content, (PAD_L + 10.0, y, inner), 64.0, &card.target, &card.names) + 8.0;
    y += kv_row(m, &mut content, (PAD_L + 10.0, y, inner), 64.0, "Schedule", &card.schedule) + 8.0;
    let box_h = y - 8.0 + 10.0 - PAD_T;
    out.boxed((PAD_L, PAD_T, w, box_h), [8.0; 4], Paint::SearchFill, Paint::Border, 1.0, "delete-box");
    out.pieces.extend(content.pieces);
    out.hits.extend(content.hits);
    let btns = [Btn { label: "Cancel".into(), primary: false, opacity: 1.0, hit: Hit::Bar(0) }, Btn { label: "Delete".into(), primary: false, opacity: 1.0, hit: Hit::Bar(1) }];
    let top = PAD_T + box_h;
    let before = out.pieces.len();
    out.h = top + bar(m, top, "", &btns, &mut out);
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
}
