//! The guided setup card's data: the finished steps and the active step from a `rule_form`
//! payload with a `stage`, and what a click on it sends.

pub mod setup_layout;

use super::card_shell::names_list::Names;
use super::{pick_line, Act, Hit};
use serde_json::Value;

/// The order the setup asks its steps in.
const ASKED: [&str; 4] = ["target", "schedule", "penalty", "name"];

#[derive(Clone, Debug, PartialEq)]
pub struct Step { pub field: String, pub label: String, pub value: String, pub chosen: bool, pub names: Names }

/// The steps to show (finished ones, then the active one) and whether this is the review stage.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Setup { pub steps: Vec<Step>, pub review: bool }

fn text(v: &Value, key: &str) -> String { v.get(key).and_then(Value::as_str).unwrap_or("").to_string() }

/// The setup of a `rule_form` payload that has a `stage`; None for anything else.
pub fn parse(event: &Value) -> Option<Setup> {
    let form = event.get("rule_form").filter(|f| f.is_object())?;
    if form.get("editing").and_then(Value::as_bool) == Some(true) { return None; }
    let review = match form.get("stage").and_then(Value::as_str)? { "review" => true, "step" => false, _ => return None };
    let mut steps: Vec<Step> = form.get("done").and_then(Value::as_array).map(|a| a.iter().map(|d| {
        let field = text(d, "field");
        Step { label: if text(d, "label").is_empty() { field.clone() } else { text(d, "label") }, value: text(d, "value"), chosen: true, field, names: Names::read(d) }
    }).filter(|s| !s.field.is_empty()).collect()).unwrap_or_default();
    if !review {
        let fields = form.get("fields").and_then(Value::as_array).cloned().unwrap_or_default();
        let named = form.get("active").and_then(Value::as_str).map(str::to_string);
        let key = named.or_else(|| ASKED.iter().find(|k| !steps.iter().any(|s| s.field == **k)).map(|k| k.to_string()));
        if let Some(key) = key.filter(|k| !steps.iter().any(|s| s.field == *k)) {
            let label = fields.iter().find(|f| text(f, "field") == key).map(|f| text(f, "label")).filter(|l| !l.is_empty()).unwrap_or_else(|| key.clone());
            steps.push(Step { field: key, label, value: String::new(), chosen: false, names: Names::default() });
        }
    }
    Some(Setup { steps, review })
}

impl Setup {
    /// A click: a finished step jumps back to it; the review bar cancels or saves.
    pub fn click(&self, hit: Hit) -> Act {
        match hit {
            Hit::Step(i) => match self.steps.get(i) {
                Some(step) if step.chosen => Act::Send(pick_line("rule_form", &format!("jump:{}", step.field))),
                _ => Act::None,
            },
            Hit::Bar(i) if self.review => Act::Send(pick_line("review_rule", if i == 0 { "cancel_rule" } else { "save_rule" })),
            _ => Act::None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn done_steps_then_the_first_unanswered_one() {
        let event = json!({ "rule_form": { "stage": "step", "done": [{ "field": "target", "label": "Target", "value": "x.com" }],
            "fields": [{ "field": "schedule", "label": "Schedule", "value": "", "chosen": false }] } });
        let setup = parse(&event).expect("a setup");
        assert_eq!(setup.steps.iter().map(|s| (s.field.as_str(), s.chosen)).collect::<Vec<_>>(), [("target", true), ("schedule", false)]);
        assert_eq!(setup.click(Hit::Step(0)), Act::Send(r#"{"action":"footer_pick","id":"jump:target","node":"rule_form"}"#.into()));
        assert_eq!(setup.click(Hit::Step(1)), Act::None);
        assert!(parse(&json!({ "rule_form": { "editing": true, "stage": "step" } })).is_none());
        assert!(parse(&json!({ "rule_form": { "fields": [] } })).is_none());
    }

    #[test]
    fn review_has_no_active_step_and_a_bar() {
        let event = json!({ "rule_form": { "stage": "review", "done": [{ "field": "name", "label": "Name", "value": "Focus" }] } });
        let setup = parse(&event).unwrap();
        assert!(setup.review && setup.steps.len() == 1);
        assert_eq!(setup.click(Hit::Bar(1)), Act::Send(r#"{"action":"footer_pick","id":"save_rule","node":"review_rule"}"#.into()));
    }
}
