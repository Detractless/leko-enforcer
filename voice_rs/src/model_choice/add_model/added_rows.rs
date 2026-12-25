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
    rows_with(pill_config, &[])
}

/// The rows, with the ids of the local models that are downloading now. A local model needs the
/// helper and llama.cpp; its state comes from its file or folder.
pub fn rows_with(pill_config: &Path, loading: &[String]) -> Vec<Value> {
    let found = is_runnable(&helper().exe);
    let (models_dir, llama) = (crate::model_choice::picked_model::here().models_dir, crate::model_choice::local_runner::llama_found());
    entries(pill_config)
        .iter()
        .map(|e| {
            let state = match (e.is_local(), found) {
                (true, true) => super::local_rows::state(e, &models_dir, llama, loading),
                (true, false) => "connect",
                _ => if callable(e, found) { "ready" } else { "connect" },
            };
            json!({ "id": e.id, "name": e.name, "group": "tool", "kind": e.kind, "state": state })
        })
        .collect()
}
