//! The `look` word: one read-only look-up of a Hugging Face model. It asks for the file list with
//! sizes and checksums, picks the one file to download and prints it. Nothing is saved and
//! nothing is downloaded. All text from the web is untrusted: it is read as data, every field is
//! checked, and none of it is echoed back in a message.

use std::time::Duration;

use leko_core::model_catalog::{local_entry, size_text};
use serde_json::{json, Value};

use super::{hub_answer, mac_limits};
use crate::fail::Fail;
use crate::options::Options;

const ANSWER_CAP: usize = 8 * 1024 * 1024;
const HUB: &str = "https://huggingface.co";

/// The one line of the `look` word for a picked file.
pub fn line(repo: &str, pick: &hub_answer::Pick) -> String {
    let name = repo.rsplit('/').next().unwrap_or(repo);
    json!({
        "ok": true, "name": name, "repo": repo, "revision": pick.commit, "file": pick.file,
        "bytes": pick.bytes, "sha256": pick.sha256, "size": size_text(pick.bytes),
    }).to_string()
}

pub async fn run(opts: &Options, repo: &str) -> Result<String, Fail> {
    if !local_entry::is_repo_name(repo) { return Err(Fail::new("bad_name", "that is not a Hugging Face name like owner/model")); }
    let (memory, free) = mac_limits::read(opts)?;
    let base = opts.local.hub_url.as_deref().unwrap_or(HUB);
    let http = reqwest::Client::builder()
        .user_agent("leko-model-ask")
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(10))
        .timeout(opts.local.total.min(Duration::from_secs(15)))
        .build()
        .map_err(|_| Fail::new("service_error", "the web client could not start"))?;
    let offline = |e: reqwest::Error| if e.is_timeout() { Fail::new("slow", "Hugging Face did not answer in time") } else { Fail::new("offline", "no connection") };
    let mut resp = http.get(format!("{base}/api/models/{repo}?blobs=true")).send().await.map_err(offline)?;
    let status = resp.status();
    if status.is_redirection() { return Err(Fail::new("redirect", "Hugging Face sent the request somewhere else; it was not followed")); }
    match status.as_u16() {
        200 => {}
        401 | 403 => return Err(Fail::new("gated", "that model needs a login on Hugging Face, so it cannot be added here")),
        404 => return Err(Fail::new("not_found", "Hugging Face has no model with that name")),
        _ => return Err(Fail::new("service_error", "Hugging Face answered with an error")),
    }
    let mut body = Vec::new();
    while let Some(chunk) = resp.chunk().await.map_err(offline)? {
        body.extend_from_slice(&chunk);
        if body.len() > ANSWER_CAP { return Err(Fail::new("bad_answer", "the Hugging Face answer is too long")); }
    }
    let answer: Value = serde_json::from_slice(&body).map_err(|_| Fail::new("bad_answer", "Hugging Face gave an answer that cannot be used"))?;
    let pick = hub_answer::pick(&answer, memory, free)?;
    Ok(line(repo, &pick))
}
