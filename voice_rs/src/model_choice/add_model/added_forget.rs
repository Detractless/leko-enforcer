//! `remove_model_<id>` for an added model: the helper program deletes the entry and its key, then
//! the list is looked at again and a choice that pointed at the model goes back to Instant (or to
//! the first ready model when Instant is not ready). A helper that fails changes nothing here.

use std::path::Path;
use std::time::Duration;

use super::{entry, helper, Helper};
use crate::model_choice::chosen_model::{save, INSTANT};
use crate::model_choice::{model_actions, model_list, picked_model};
use crate::teacher::cli_call::{run, Call, Outcome};

/// Runs `leko-model-ask remove <id>`; Err is one plain line.
fn run_remove(pill_config: &Path, id: &str, helper: &Helper) -> Result<(), String> {
    let dir = super::dir_of(pill_config);
    let mut args: Vec<String> = ["remove", id, "--support-dir"].iter().map(|a| a.to_string()).collect();
    args.push(dir.to_string_lossy().into_owned());
    args.extend(helper.extra.iter().cloned());
    let env = ["HOME", "USER"].iter().filter_map(|k| std::env::var(k).ok().map(|v| (k.to_string(), v))).collect();
    let never = || false;
    let call = Call { cli: &helper.exe, args, stdin: String::new(), env, timeout: Duration::from_secs(15), max_bytes: 4096, output_file: None, cancelled: &never };
    match run(&call) {
        Outcome::Done { code: Some(0), .. } => Ok(()),
        Outcome::Done { stderr, .. } => Err(format!("the helper did not remove {id}: {}", stderr.lines().next().unwrap_or("no reason given"))),
        _ => Err(format!("the helper did not remove {id}")),
    }
}

/// Carries out the removal. Returns false when `id` is not an added model (nothing was done).
pub fn forget(pill_config: &Path, id: &str) -> bool {
    if entry(pill_config, id).is_none() {
        return false;
    }
    if let Err(line) = run_remove(pill_config, id, &helper()) {
        eprintln!("[leko-voice] model: {line}, it stays on the list");
        return true;
    }
    if picked_model::load_id(pill_config) == id && save(pill_config, INSTANT).is_err() {
        eprintln!("[leko-voice] model: the choice could not be moved off {id}");
    }
    let entries = model_list::refresh(pill_config);
    model_actions::keep_pick_in(pill_config, &entries, &picked_model::here());
    picked_model::sync(pill_config);
    true
}
