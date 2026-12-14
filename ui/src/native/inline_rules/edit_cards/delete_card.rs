//! The delete confirmation: the question is the prompt, a recessed box shows the rule's Target and
//! Schedule, and the bar offers Cancel and a primary "Delete NAME". The two buttons send the
//! `confirm_delete` picks `no` and `yes`.

use crate::native::inline_rules::card_shell::shell_layout::{bar, kv_row, Btn, Measure, Paint, Scene, CARD_W, PAD_L, PAD_R, PAD_T};
use crate::native::inline_rules::{pick_line, Act, Hit};
use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DeleteCard { pub name: String, pub target: String, pub schedule: String }

fn text(v: &Value, key: &str) -> String { v.get(key).and_then(Value::as_str).unwrap_or("").to_string() }

/// The confirmation of a `delete_confirm` payload; None when it has no name.
pub fn parse(event: &Value) -> Option<DeleteCard> {
    let d = event.get("delete_confirm").filter(|d| d.is_object())?;
    let card = DeleteCard { name: text(d, "name"), target: text(d, "target"), schedule: text(d, "schedule") };
    (!card.name.is_empty()).then_some(card)
}

impl DeleteCard {
    pub fn click(&self, hit: Hit) -> Act {
        match hit {
            Hit::Bar(i) => Act::Send(pick_line("confirm_delete", if i == 0 { "no" } else { "yes" })),
            _ => Act::None,
        }
    }

    /// The label of the primary button.
    pub fn primary_label(&self) -> String { format!("Delete {}", self.name) }
}

/// The delete body, below the hairline.
pub fn body(m: Measure, card: &DeleteCard) -> Scene {
    let mut out = Scene::default();
    let w = CARD_W - PAD_L - PAD_R;
    let inner = w - 20.0;
    let mut y = PAD_T + 10.0;
    let rows = [("Target", &card.target), ("Schedule", &card.schedule)];
    let mut content = Scene::default();
    for (label, value) in rows {
        y += kv_row(m, &mut content, (PAD_L + 10.0, y, inner), 64.0, label, value) + 8.0;
    }
    let box_h = y - 8.0 + 10.0 - PAD_T;
    out.boxed((PAD_L, PAD_T, w, box_h), [8.0; 4], Paint::SearchFill, Paint::Border, 1.0, "delete-box");
    out.pieces.extend(content.pieces);
    let btns = [Btn { label: "Cancel".into(), primary: false, opacity: 1.0, hit: Hit::Bar(0) }, Btn { label: card.primary_label(), primary: true, opacity: 1.0, hit: Hit::Bar(1) }];
    let top = PAD_T + box_h;
    out.h = top + bar(m, top, "", &btns, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::inline_rules::card_shell::shell_layout::{fake, Piece};
    use serde_json::json;

    #[test]
    fn confirmation_shows_the_rule_and_sends_no_or_yes() {
        let card = parse(&json!({ "delete_confirm": { "name": "News", "target": "Websites: news.com", "schedule": "Always On" } })).unwrap();
        let scene = body(&fake, &card);
        let words: Vec<&str> = scene.pieces.iter().filter_map(|p| match p { Piece::Text { text, .. } => Some(text.as_str()), _ => None }).collect();
        for want in ["Target", "Websites: news.com", "Schedule", "Always On", "Cancel", "Delete News"] { assert!(words.contains(&want), "{want} in {words:?}"); }
        assert!(scene.pieces.iter().any(|p| matches!(p, Piece::Box { name: "delete-box", .. })));
        assert_eq!(card.click(Hit::Bar(0)), Act::Send(r#"{"action":"footer_pick","id":"no","node":"confirm_delete"}"#.into()));
        assert_eq!(card.click(Hit::Bar(1)), Act::Send(r#"{"action":"footer_pick","id":"yes","node":"confirm_delete"}"#.into()));
        assert!(parse(&json!({ "delete_confirm": { "target": "x" } })).is_none());
    }
}
