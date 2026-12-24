//! The probe's bar list with added models: the scene key `list` set to "added" opens the bar's
//! model list over a written list with one added model, and "nine" over one with nine rows.

use crate::native::model_strip::strip_lists::{ModelChoice, StripLists};
use serde_json::{json, Value};

/// True when `kind` is one of the two lists this file writes.
pub fn is_added_list(kind: &str) -> bool { matches!(kind, "added" | "nine") }

/// Writes the model list for `kind` into `lists`, with Instant in use. Other values change nothing.
pub fn fill(lists: &mut StripLists, kind: &str) {
    let e = |id: &str, name: &str, group: &str| json!({ "id": id, "name": name, "group": group, "state": "ready" });
    let mut list: Vec<Value> = vec![e("instant", "Instant", "device")];
    match kind {
        "added" => list.push(e("qwen-4", "Qwen 4", "device")),
        "nine" => list.extend((1..=8).map(|i| e(&format!("model-{i}"), &if i == 3 { "Qwen Coder Large Instruct 7B".to_string() } else { format!("Model {i}") }, "device"))),
        _ => return,
    }
    list.push(e("claude", "Claude", "tool"));
    lists.follow(ModelChoice::from_value(&json!({ "chosenModel": "instant", "modelList": list })));
}
