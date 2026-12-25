//! The `ask` word: the prompt on the input goes to the entry's service or tool, and the answer
//! text comes back as `{"result": "..."}` on the output, the shape the voice service reads from
//! the built-in tools. The key is read from the Keychain here and goes into one request header.

use leko_core::model_catalog::added_list;

use crate::fail::Fail;
use crate::model_services::{service_call::Client, service_table};
use crate::model_tools::tool_run;
use crate::options::Options;
use crate::stdin_text;

const PROMPT_CAP: usize = 1024 * 1024;

pub async fn run(opts: &Options, id: &str) -> Result<String, Fail> {
    let prompt = stdin_text::read_capped(PROMPT_CAP)?;
    if prompt.trim().is_empty() { return Err(Fail::new("bad_request", "there is no message to send")); }
    let list = added_list::load(&opts.support_dir).map_err(|line| Fail { why: "list_broken", line, close: Vec::new() })?;
    let entry = list.find(id).ok_or_else(|| Fail::new("unknown_model", "that model is not in the list"))?;
    let answer = match entry.kind.as_str() {
        "key" => {
            let key = opts.key_store().read(id).map_err(|line| Fail { why: "keychain", line, close: Vec::new() })?;
            let key = key.ok_or_else(|| Fail::new("no_key", "there is no key saved for that model"))?;
            let target = service_table::target(entry.text("service").unwrap_or(""), entry.text("address"), opts.base_url.as_deref())?;
            Client::new(target, &key, opts.total)?.chat(entry.text("model").unwrap_or(""), &prompt).await?
        }
        "tool" => tool_run::run(entry.text("command").unwrap_or(""), entry.text("args").unwrap_or(""), &prompt)?,
        "file" | "hub" => crate::local_runner::local_chat::run(opts, id, &prompt).await?,
        _ => return Err(Fail::new("kind_unsupported", "this program cannot ask that kind of model")),
    };
    Ok(serde_json::json!({ "result": answer }).to_string())
}
