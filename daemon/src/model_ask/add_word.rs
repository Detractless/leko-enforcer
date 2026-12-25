//! The `add` word: one JSON request on the input, one saved entry or one reason it was not.
//! A key model is checked with the service's own model list before anything is saved: the key
//! must be accepted and the model name must be in the list. Nothing is saved on any failure.

use leko_core::model_catalog::added_list::{self, AddedList, MAX_NAME};
use serde_json::{json, Map, Value};

use crate::fail::Fail;
use crate::model_keys::key_rules;
use crate::model_services::{model_names, service_call::Client, service_table};
use crate::model_tools::{tool_find, tool_run};
use crate::options::Options;
use crate::stdin_text;

pub struct Added {
    pub id: String,
    pub name: String,
    pub already: bool,
}

impl Added {
    pub fn line(&self) -> String {
        json!({ "ok": true, "id": self.id, "name": self.name, "already": self.already }).to_string()
    }
}

/// A text field of the request: trimmed, not empty, not longer than `max`, no control character.
fn field(req: &Value, name: &'static str, max: usize) -> Result<String, Fail> {
    let text = req.get(name).and_then(Value::as_str).unwrap_or("").trim().to_string();
    if text.is_empty() { return Err(Fail::new("missing_field", &format!("{name} is needed"))); }
    if text.chars().count() > max || text.chars().any(char::is_control) {
        return Err(Fail::new("bad_field", &format!("{name} is too long or holds a control character")));
    }
    Ok(text)
}

fn fields_of(pairs: &[(&str, &str)]) -> Map<String, Value> {
    pairs.iter().map(|(k, v)| (k.to_string(), json!(v))).collect()
}

pub async fn run(opts: &Options) -> Result<Added, Fail> {
    let input = stdin_text::read_capped(8 * 1024)?;
    let req: Value = serde_json::from_str(&input).map_err(|_| Fail::new("bad_request", "the request is not readable"))?;
    let list = added_list::load(&opts.support_dir).map_err(|line| Fail { why: "list_broken", line, close: Vec::new() })?;
    match req.get("kind").and_then(Value::as_str) {
        Some("key") => add_key(opts, &req, list).await,
        Some("tool") => add_tool(opts, &req, list),
        Some(kind @ ("file" | "hub")) => crate::model_hub::add_local::run(opts, &req, list, kind),
        _ => Err(Fail::new("bad_request", "the kind must be key or tool")),
    }
}

async fn add_key(opts: &Options, req: &Value, list: AddedList) -> Result<Added, Fail> {
    let service = field(req, "service", 20)?;
    let model = field(req, "model", MAX_NAME)?;
    if model.contains(char::is_whitespace) { return Err(Fail::new("bad_field", "model has a space in it")); }
    let key = key_rules::clean(req.get("key").and_then(Value::as_str).unwrap_or("")).map_err(|_| Fail::new("bad_key", "that key cannot be used"))?;
    let address = if service == "other" { Some(service_table::other_address(&field(req, "address", 300)?)?) } else { None };
    let target = service_table::target(&service, address.as_deref(), opts.base_url.as_deref())?;
    let mut pairs = vec![("service", service.as_str()), ("model", model.as_str())];
    if let Some(a) = &address { pairs.push(("address", a.as_str())); }
    let fields = fields_of(&pairs);
    let mut next = list.clone();
    let (id, already) = next.add(&model, "key", fields);
    if already { return Ok(Added { id, name: model, already }); }

    let client = Client::new(target, &key, opts.total)?;
    let names = client.list_names().await?;
    if !names.contains(&model) && !client.knows_by_lookup(&model).await {
        return Err(Fail::new("no_model", "the service has no model with that name").with_close(model_names::close_names(&model, &names)));
    }
    let store = opts.key_store();
    store.save(&id, &key).map_err(|line| Fail { why: "keychain", line, close: Vec::new() })?;
    if let Err(line) = added_list::save(&opts.support_dir, &next) {
        let _ = store.delete(&id);
        return Err(Fail { why: "list_save", line, close: Vec::new() });
    }
    Ok(Added { id, name: model, already })
}

fn add_tool(opts: &Options, req: &Value, list: AddedList) -> Result<Added, Fail> {
    let name = field(req, "name", MAX_NAME)?;
    let command = tool_find::find(&field(req, "command", 500)?)?;
    let args = req.get("args").and_then(Value::as_str).unwrap_or("").trim().to_string();
    if args.chars().count() > 500 || args.chars().any(|c| c.is_control()) { return Err(Fail::new("bad_field", "args is too long or holds a control character")); }
    tool_run::split_words(&args)?;
    let command = command.to_string_lossy().to_string();
    let mut next = list;
    let (id, already) = next.add(&name, "tool", fields_of(&[("command", &command), ("args", &args)]));
    if !already {
        added_list::save(&opts.support_dir, &next).map_err(|line| Fail { why: "list_save", line, close: Vec::new() })?;
    }
    let name = next.find(&id).map(|e| e.name.clone()).unwrap_or(name);
    Ok(Added { id, name, already })
}
