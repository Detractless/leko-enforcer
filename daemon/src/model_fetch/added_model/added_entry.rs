//! Reads an added model's download from the list folder: the repo, the commit, the one file, its
//! size and its checksum. The entry has been checked with the same rules as the built-in list. The
//! folder is named after the model id, so it can never collide with a listed model.

use std::path::Path;

use leko_core::model_catalog::{added_list, local_entry, CatalogEntry, CatalogFile};

use crate::progress_lines::Fail;

pub fn load(dir: &Path, id: &str) -> Result<CatalogEntry, Fail> {
    let list = added_list::load(dir).map_err(|why| Fail::Usage(format!("cannot read the added models: {why}")))?;
    let entry = list.find(id).ok_or_else(|| Fail::Usage(format!("unknown model \"{id}\"")))?;
    if entry.kind != local_entry::HUB { return Err(Fail::Usage(format!("model \"{id}\" has nothing to download"))); }
    local_entry::check(&entry.kind, &entry.fields).map_err(|why| Fail::Usage(format!("model \"{id}\": {why}")))?;
    let text = |key: &str| entry.text(key).unwrap_or("").to_string();
    Ok(CatalogEntry {
        id: entry.id.clone(),
        name: entry.name.clone(),
        repo: text("repo"),
        revision: text("revision").to_ascii_lowercase(),
        folder: entry.id.clone(),
        kind: "added".to_string(),
        files: vec![CatalogFile { name: text("file"), bytes: entry.fields.get("bytes").and_then(|b| b.as_u64()).unwrap_or(0), sha256: text("sha256").to_ascii_lowercase() }],
    })
}
