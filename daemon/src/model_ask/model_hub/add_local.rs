//! The `add` word for the kinds "hub" and "file". A "hub" request is what `look` printed, sent
//! back after the user confirmed: every field is checked again, and the size limits are checked
//! again. A "file" request names a model file on this Mac, which is checked inside and against the
//! memory limit and then used where it is: it is never copied, moved or deleted. Nothing is saved on
//! any failure.

use leko_core::model_catalog::added_list::{self, AddedList, MAX_NAME};
use leko_core::model_catalog::local_entry;
use serde_json::{json, Map, Value};

use super::{gguf_check, mac_limits};
use crate::add_word::Added;
use crate::fail::Fail;
use crate::model_search::net_text::clean;
use crate::options::Options;

fn text(req: &Value, key: &str) -> String { req.get(key).and_then(Value::as_str).unwrap_or("").trim().to_string() }

fn clean_name(req: &Value, fallback: &str) -> Result<String, Fail> {
    let name = { let n = text(req, "name"); if n.is_empty() { fallback.to_string() } else { n } };
    if name.is_empty() || name.chars().count() > MAX_NAME || name.chars().any(char::is_control) {
        return Err(Fail::new("bad_field", "name is missing, too long or holds a control character"));
    }
    Ok(name)
}

/// The facts the page showed (`about` of the request), each cleaned and cut again; only the five
/// known keys are kept and an empty result is nothing.
fn clean_about(req: &Value) -> Option<Value> {
    let given = req.get("about")?.as_object()?;
    let mut out = Map::new();
    for (key, max) in [("maker", 60), ("author", 60), ("since", 10), ("license", 40), ("description", 300)] {
        let text = given.get(key).and_then(Value::as_str).map(|t| clean(t, max)).filter(|t| !t.is_empty());
        if let Some(t) = text { out.insert(key.to_string(), json!(t)); }
    }
    (!out.is_empty()).then_some(Value::Object(out))
}

pub fn run(opts: &Options, req: &Value, list: AddedList, kind: &str) -> Result<Added, Fail> {
    let mut fields = Map::new();
    let name = if kind == local_entry::FILE {
        let path = text(req, "path");
        let size = gguf_check::check(std::path::Path::new(&path)).map_err(|why| Fail::new("bad_file", &why))?;
        if !mac_limits::fits_memory(size, mac_limits::memory(opts)?) { return Err(mac_limits::over_memory()); }
        fields.insert("path".to_string(), json!(path));
        let stem = std::path::Path::new(&path).file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
        clean_name(req, &stem)?
    } else {
        for key in ["repo", "revision", "file", "sha256"] { fields.insert(key.to_string(), json!(text(req, key))); }
        fields.insert("bytes".to_string(), req.get("bytes").cloned().unwrap_or(Value::Null));
        let bytes = req.get("bytes").and_then(Value::as_u64).unwrap_or(0);
        let (memory, free) = mac_limits::read(opts)?;
        if !mac_limits::fits_memory(bytes, memory) { return Err(mac_limits::over_memory()); }
        if free < bytes.saturating_add(leko_core::model_catalog::RESERVE_MB * 1_000_000) { return Err(Fail::new("no_room", "there is not enough free space on this Mac for that model")); }
        let repo = text(req, "repo");
        clean_name(req, repo.rsplit('/').next().unwrap_or(""))?
    };
    local_entry::check(kind, &fields).map_err(|why| Fail::new("bad_field", &why))?;
    if let Some(about) = clean_about(req) { fields.insert(added_list::ABOUT.to_string(), about); }
    let mut next = list;
    let (id, already) = next.add(&name, kind, fields);
    if !already {
        added_list::save(&opts.support_dir, &next).map_err(|line| Fail { why: "list_save", line, close: Vec::new() })?;
    }
    let name = next.find(&id).map(|e| e.name.clone()).unwrap_or(name);
    Ok(Added { id, name, already })
}
