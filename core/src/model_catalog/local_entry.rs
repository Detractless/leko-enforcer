//! The two local kinds of added model and the checks of their fields. "file" is a model file the
//! user picked, used where it is. "hub" is a model file the app downloads from Hugging Face by
//! commit, size and checksum. The same rules serve the helper, the download program and the voice
//! service, so a field one of them accepts is never refused by another.

use serde_json::{Map, Value};

use super::catalog_entry::{is_hex, is_plain_name};

pub const FILE: &str = "file";
pub const HUB: &str = "hub";

/// True for the kinds that run on this Mac.
pub fn is_local_kind(kind: &str) -> bool { kind == FILE || kind == HUB }

fn text<'a>(fields: &'a Map<String, Value>, key: &str) -> Result<&'a str, String> {
    match fields.get(key).and_then(Value::as_str) {
        Some(t) if !t.trim().is_empty() && !t.chars().any(char::is_control) => Ok(t),
        _ => Err(format!("{key} is missing or not plain text")),
    }
}

/// A Hugging Face name: owner/model, letters, digits, dot, dash and underscore only.
pub fn is_repo_name(repo: &str) -> bool {
    let part = |p: &str| !p.is_empty() && p.len() <= 96 && p != "." && !p.contains("..") && p.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'));
    matches!(repo.split_once('/'), Some((owner, model)) if part(owner) && part(model))
}

/// A model file name: plain and ending in .gguf.
pub fn is_gguf_name(name: &str) -> bool { is_plain_name(name) && name.to_ascii_lowercase().ends_with(".gguf") && name.len() <= 200 }

/// Checks the fields of a local entry of `kind`; the error says which field is wrong.
pub fn check(kind: &str, fields: &Map<String, Value>) -> Result<(), String> {
    match kind {
        FILE => {
            let path = text(fields, "path")?;
            if !path.starts_with('/') || !path.to_ascii_lowercase().ends_with(".gguf") { return Err("path must be a full path to a .gguf file".to_string()); }
            Ok(())
        }
        HUB => {
            if !is_repo_name(text(fields, "repo")?) { return Err("repo must be owner/model".to_string()); }
            if !is_hex(text(fields, "revision")?, 40) { return Err("revision must be 40 hex characters".to_string()); }
            if !is_gguf_name(text(fields, "file")?) { return Err("file must be a plain .gguf name".to_string()); }
            if !fields.get("bytes").and_then(Value::as_u64).is_some_and(|b| b > 0) { return Err("bytes must be a whole number".to_string()); }
            if !is_hex(text(fields, "sha256")?, 64) { return Err("sha256 must be 64 hex characters".to_string()); }
            Ok(())
        }
        _ => Err("kind is not a local kind".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn hub() -> Map<String, Value> {
        json!({ "repo": "ggml-org/SmolLM3-3B-GGUF", "revision": "89abcdef0123456789abcdef0123456789abcdef", "file": "SmolLM3-Q4_K_M.gguf", "bytes": 1915305312u64, "sha256": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" })
            .as_object().unwrap().clone()
    }

    #[test]
    fn local_fields_are_checked_with_the_catalog_rules() {
        assert!(check(HUB, &hub()).is_ok());
        for (key, bad) in [("repo", json!("no-slash")), ("repo", json!("a/b/c")), ("revision", json!("main")), ("file", json!("../x.gguf")), ("file", json!("a.bin")), ("bytes", json!(0)), ("sha256", json!("abcd"))] {
            let mut f = hub();
            f.insert(key.to_string(), bad);
            assert!(check(HUB, &f).unwrap_err().contains(key), "{key}");
        }
        let file = |p: &str| json!({ "path": p }).as_object().unwrap().clone();
        assert!(check(FILE, &file("/data/x/model.GGUF")).is_ok());
        assert!(check(FILE, &file("model.gguf")).is_err() && check(FILE, &file("/x/model.txt")).is_err());
        assert!(check("key", &hub()).is_err() && is_local_kind(FILE) && !is_local_kind("tool"));
    }
}
