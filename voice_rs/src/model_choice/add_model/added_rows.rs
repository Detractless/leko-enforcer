//! The rows of the added models in `modelList`: the group is `tool` (they sit below the built-in
//! tools), and `kind` tells the bar which line to show. A model the voice service cannot call
//! now (the helper or the user's own program is gone) shows `connect`, so it cannot be picked.

use std::path::Path;

use leko_core::model_catalog::added_list::AddedEntry;
use serde_json::{json, Value};

use super::{entries, helper};
use crate::teacher::cli_finder::is_runnable;

/// True when the model can be called now.
fn callable(entry: &AddedEntry, helper_found: bool) -> bool {
    helper_found && (entry.kind != "tool" || entry.text("command").is_some_and(|c| is_runnable(Path::new(c))))
}

/// The rows of the added models, in the order they were added.
pub fn rows(pill_config: &Path) -> Vec<Value> {
    let found = is_runnable(&helper().exe);
    entries(pill_config)
        .iter()
        .map(|e| json!({ "id": e.id, "name": e.name, "group": "tool", "kind": e.kind, "state": if callable(e, found) { "ready" } else { "connect" } }))
        .collect()
}
