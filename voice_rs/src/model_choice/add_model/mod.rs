//! The models the user added (a cloud model by key or by a command-line tool). The list is read
//! from `added-models.json` beside `pill-config.json`; only the helper program `leko-model-ask`
//! writes it, and only that program touches a key or a model service. Here a model is called like
//! the other tools: through the harness, with the helper as the command.

pub mod added_forget;
pub mod added_rows;
pub mod added_settings;
pub mod local_rows;

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use leko_core::model_catalog::added_list::{self, AddedEntry};

/// The helper program and any extra words for it. Tests swap it; the running service uses the
/// program that sits beside its own.
#[derive(Clone, Debug, Default)]
pub struct Helper {
    pub exe: PathBuf,
    pub extra: Vec<String>,
}

static OVERRIDE: Mutex<Option<Helper>> = Mutex::new(None);

/// Swaps the helper for a test; `None` brings the real one back.
pub fn use_helper(helper: Option<Helper>) {
    *OVERRIDE.lock().unwrap_or_else(|p| p.into_inner()) = helper;
}

/// The helper in use.
pub fn helper() -> Helper {
    let swapped = OVERRIDE.lock().unwrap_or_else(|p| p.into_inner()).clone();
    swapped.unwrap_or_else(|| Helper {
        exe: std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("leko-model-ask"))).unwrap_or_default(),
        extra: Vec::new(),
    })
}

/// The folder of the added list: the one that holds `pill-config.json`.
pub fn dir_of(pill_config: &Path) -> PathBuf {
    pill_config.parent().map(Path::to_path_buf).unwrap_or_default()
}

/// Every added model, in the order they were added. A broken list reads as none, with one line.
pub fn entries(pill_config: &Path) -> Vec<AddedEntry> {
    added_list::load_or_empty(&dir_of(pill_config)).entries
}

/// One added model by id.
pub fn entry(pill_config: &Path, id: &str) -> Option<AddedEntry> {
    entries(pill_config).into_iter().find(|e| e.id == id)
}

/// The ids of every added model.
pub fn ids(pill_config: &Path) -> Vec<String> {
    entries(pill_config).into_iter().map(|e| e.id).collect()
}
