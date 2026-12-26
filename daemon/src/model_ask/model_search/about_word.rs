//! The `about` word: everything a model's page shows, read once. It asks for the model's page
//! (the exact files, the maker, the date, the license) and then for its README, whose first real
//! paragraph is the description. Nothing is saved and nothing is downloaded. A README that is
//! missing or cannot be read only means no description; the facts still come. The whole word
//! stops after 15 s. All text from the web is untrusted: it is cleaned and cut.

use leko_core::model_catalog::{local_entry, size_text};
use serde_json::{json, Value};

use super::hub_fetch::{limit, Hub};
use super::net_text::clean;
use super::search_word::{display_name, without_maker_prefix};
use super::{fit_guess, model_facts, readme_text};
use crate::fail::Fail;
use crate::model_hub::{hub_answer, mac_limits};
use crate::options::Options;

/// The one line printed. `add` is "ok" when the model can be added, else the reason's code.
pub fn about_line(repo: &str, answer: &Value, readme: Option<&str>, memory: u64, free: u64) -> String {
    let mut about = model_facts::facts(answer);
    if let Some(text) = readme.and_then(readme_text::first_paragraph) { about.insert("description".into(), json!(text)); }
    let shown = without_maker_prefix(&display_name(repo), about.get("maker").and_then(Value::as_str), about.get("author").and_then(Value::as_str));
    let mut out = json!({ "ok": true, "repo": repo, "name": shown, "about": about, "add": "ok", "too_big": false });
    match hub_answer::pick(answer, memory, free) {
        Ok(pick) => {
            out["revision"] = json!(pick.commit);
            out["file"] = json!(clean(&pick.file, 120));
            out["bytes"] = json!(pick.bytes);
            out["sha256"] = json!(pick.sha256);
            out["size"] = json!(size_text(pick.bytes));
        }
        Err(fail) => {
            out["add"] = json!(fail.why);
            out["too_big"] = json!(fail.why == "no_memory");
            // A model in parts has no size to guess: the count covers one part only.
            if let Some(bytes) = fail.bytes {
                out["bytes"] = json!(bytes);
                out["size"] = json!(size_text(bytes));
            } else if let (Some(p), true) = (model_facts::params(answer), fail.why != "split_files") { out["size"] = json!(fit_guess::about_text(p)); }
        }
    }
    out.to_string()
}

pub async fn run(opts: &Options, repo: &str) -> Result<String, Fail> {
    if !local_entry::is_repo_name(repo) { return Err(Fail::new("bad_name", "that is not a Hugging Face name like owner/model")); }
    let (memory, free) = mac_limits::read(opts)?;
    let hub = Hub::new(opts)?;
    let both = async {
        let answer = hub.json(&format!("/api/models/{repo}?blobs=true")).await?;
        let readme = hub.get(&format!("/{repo}/raw/main/README.md")).await.ok().map(|b| String::from_utf8_lossy(&b).to_string());
        Ok::<_, Fail>((answer, readme))
    };
    let (answer, readme) = tokio::time::timeout(limit(opts), both).await.map_err(|_| Fail::new("slow", "Hugging Face did not answer in time"))??;
    Ok(about_line(repo, &answer, readme.as_deref(), memory, free))
}
