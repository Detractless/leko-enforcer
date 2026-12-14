//! The footer of a reply card: which question is open and what can be picked. The newest footer
//! is kept so the pill bridge can attach it to whatever card goes out next.

use std::sync::Mutex;

use serde_json::{json, Value};

use super::fill::fill;
use super::store::current;

static LAST: Mutex<Option<Value>> = Mutex::new(None);

/// No open question: a null node and no options.
pub fn empty_footer() -> Value {
    json!({ "node": Value::Null, "options": [] })
}

/// The footer for the open node `open`. `items` expands a generated option list (`apps`,
/// `packs`) into its entries; a node with no such list needs none.
pub fn footer_for(open: Option<&str>, items: &dyn Fn(&str) -> Vec<String>) -> Value {
    let Some(id) = open else { return empty_footer() };
    let spec = current();
    let Some(node) = spec.nodes.get(id) else { return empty_footer() };
    let mut options = Vec::new();
    for option in &node.options {
        let Some(source) = option.source.as_deref() else {
            let mut chip = json!({ "id": option.id, "label": option.label, "mode": option.mode });
            if option.primary {
                chip["primary"] = Value::Bool(true);
            }
            options.push(chip);
            continue;
        };
        let slot = match source {
            "apps" | "which_apps" => "app",
            "packs" => "pack",
            _ => "domain",
        };
        for item in items(source) {
            let label = shorten(&fill(&option.label, &[(slot, &item)], &|_| None));
            options.push(json!({ "id": item, "label": label, "mode": option.mode }));
        }
    }
    json!({ "node": id, "options": options })
}

/// The longest label the pill shows.
const MAX_LABEL_CHARS: usize = 80;

/// A label over 80 characters, cut to 79 and an ellipsis. The option id keeps the full name.
fn shorten(label: &str) -> String {
    if label.chars().count() <= MAX_LABEL_CHARS {
        return label.to_string();
    }
    let kept: String = label.chars().take(MAX_LABEL_CHARS - 1).collect();
    format!("{}…", kept.trim_end())
}

pub fn set_footer(footer: Value) {
    if let Ok(mut last) = LAST.lock() {
        *last = Some(footer);
    }
}

/// The newest footer, or the empty one before any reply.
pub fn current_footer() -> Value {
    LAST.lock().ok().and_then(|last| last.clone()).unwrap_or_else(empty_footer)
}
