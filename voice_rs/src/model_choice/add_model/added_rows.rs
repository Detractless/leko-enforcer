//! The rows of the added models in `modelList`: the group is `tool` (they sit below the built-in
//! tools), and `kind` tells the bar which line to show. A model the voice service cannot call
//! now (the helper or the user's own program is gone) shows `connect`, so it cannot be picked.

use std::path::Path;

use leko_core::model_catalog::added_list::AddedEntry;
use serde_json::{json, Value};

use super::{entries, helper};
use crate::teacher::cli_finder::is_runnable;

/// The host of an address: "https://api.example.com:8080/v1" is "api.example.com"; none when it is not a plain host.
fn host_of(address: &str) -> Option<String> {
    let rest = address.split_once("://").map_or(address, |p| p.1);
    if rest.split('/').next().is_some_and(|h| h.contains('@')) { return None; }
    let host = rest.split(['/', ':', '?', '#']).next().unwrap_or("");
    (!host.is_empty() && host.len() <= 60 && host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')).then(|| host.to_string())
}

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
            let mut row = json!({ "id": e.id, "name": e.name, "group": "tool", "kind": e.kind, "state": state });
            // What the model's page shows. Only these fields go out: never a key and never a checksum.
            if let Some(about) = e.fields.get(leko_core::model_catalog::added_list::ABOUT).filter(|a| a.is_object()) { row["about"] = about.clone(); }
            for key in ["repo", "file", "path", "service", "model"] { if let Some(v) = e.text(key) { row[key] = json!(v); } }
            // The service "other" is shown by the host of its address; the address itself never goes out.
            if e.text("service") == Some("other") { if let Some(host) = e.text("address").and_then(host_of) { row["service"] = json!(host); } }
            // A fetched model's file, for "Show in Finder", only while it is there (a ready state means the name is a plain one).
            if e.kind == "hub" && state == "ready" { if let Some(f) = e.text("file") { row["path"] = json!(models_dir.join(&e.id).join(f).to_string_lossy()); } }
            if let Some(bytes) = e.fields.get("bytes").and_then(Value::as_u64) { row["bytes"] = json!(bytes); }
            row
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::host_of;

    #[test]
    fn only_the_host_of_an_address_is_shown_and_never_a_user_or_a_path() {
        assert_eq!(host_of("https://api.example.com:8080/v1/chat?k=1").as_deref(), Some("api.example.com"));
        assert_eq!(host_of("llm.local").as_deref(), Some("llm.local"));
        assert_eq!((host_of("https://user:pw@host.example/x"), host_of(""), host_of("https:///x")), (None, None, None));
    }
}
