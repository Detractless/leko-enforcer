//! The runner of a local added model. It lives only while that model is picked: the voice service
//! starts the helper's `serve <id>` word and holds its input open; closing it ends the runner.
//! llama.cpp is looked for in the two places the helper looks in; a test can force the answer.

pub mod runner_hold;

use std::path::Path;
use std::sync::Mutex;

use serde_json::Value;

use super::add_model;
use super::chosen_model::read_object;
use super::picked_model::{load_id, ready_own};

pub use runner_hold::{ensure, held_id, stop};

const PLACES: [&str; 2] = ["/opt/homebrew/bin/llama-server", "/usr/local/bin/llama-server"];

static FORCED: Mutex<Option<bool>> = Mutex::new(None);

/// Forces the answer of `llama_found` for a test; `None` brings the real search back.
pub fn use_llama(found: Option<bool>) {
    *FORCED.lock().unwrap_or_else(|p| p.into_inner()) = found;
}

/// True when llama.cpp is on this Mac.
pub fn llama_found() -> bool {
    let forced = *FORCED.lock().unwrap_or_else(|p| p.into_inner());
    forced.unwrap_or_else(|| PLACES.iter().any(|p| Path::new(p).is_file()))
}

/// True when `id` is an added model that runs on this Mac.
pub fn is_local(pill_config: &Path, id: &str) -> bool {
    add_model::entry(pill_config, id).is_some_and(|e| e.is_local())
}

/// Makes the runner follow the saved pick: started for a ready local model, ended for anything else.
pub fn follow(pill_config: &Path) {
    let cfg: Value = read_object(pill_config).unwrap_or_default();
    let id = load_id(pill_config);
    if llama_found() && ready_own(&cfg).contains(&id) && is_local(pill_config, &id) {
        ensure(pill_config, &id);
    } else {
        stop();
    }
}
