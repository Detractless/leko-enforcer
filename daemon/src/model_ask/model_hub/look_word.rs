//! The `look` word: one read-only look-up of a Hugging Face model. It asks for the file list with
//! sizes and checksums, picks the one file to download and prints it. Nothing is saved and
//! nothing is downloaded. All text from the web is untrusted: it is read as data, every field is
//! checked, and none of it is echoed back in a message.

use leko_core::model_catalog::{local_entry, size_text};
use serde_json::json;

use super::{hub_answer, mac_limits};
use crate::fail::Fail;
use crate::model_search::hub_fetch::Hub;
use crate::options::Options;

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
    let answer = Hub::new(opts)?.json(&format!("/api/models/{repo}?blobs=true")).await?;
    let pick = hub_answer::pick(&answer, memory, free)?;
    Ok(line(repo, &pick))
}
