//! Holds the one `serve <id>` helper that runs a local model's runner. The helper ends the runner
//! when its input closes, so closing it here is the stop. A helper that died is started again by the
//! next `ensure`; one that does not end within five seconds is killed.

use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::model_choice::add_model::{dir_of, helper};

struct Held {
    id: String,
    child: Child,
}

static HELD: Mutex<Option<Held>> = Mutex::new(None);

fn start(pill_config: &Path, id: &str) -> Result<Held, String> {
    let helper = helper();
    let mut cmd = Command::new(&helper.exe);
    cmd.args(["serve", id, "--support-dir"]).arg(dir_of(pill_config)).args(&helper.extra);
    cmd.env_clear();
    for key in ["HOME", "USER", "PATH"] {
        if let Ok(value) = std::env::var(key) {
            cmd.env(key, value);
        }
    }
    let child = cmd.process_group(0).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
    Ok(Held { id: id.to_string(), child })
}

/// Closes the input of a held helper and waits for it to end; after five seconds it is killed.
fn end(mut held: Held) {
    drop(held.child.stdin.take());
    let began = Instant::now();
    while began.elapsed() < Duration::from_secs(5) {
        if held.child.try_wait().ok().flatten().is_some() {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = held.child.kill();
    let _ = held.child.wait();
}

/// Makes sure the runner of `id` is held: nothing is done when it already is and still alive; the
/// runner of another model is ended first, so one local model is loaded at most.
pub fn ensure(pill_config: &Path, id: &str) {
    let mut slot = HELD.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(held) = slot.as_mut() {
        if held.id == id && held.child.try_wait().ok().flatten().is_none() {
            return;
        }
    }
    if let Some(old) = slot.take() {
        end(old);
    }
    match start(pill_config, id) {
        Ok(held) => *slot = Some(held),
        Err(why) => eprintln!("[leko-voice] model: the runner of {id} did not start ({why})"),
    }
}

/// Ends the runner, if one is held.
pub fn stop() {
    let held = HELD.lock().unwrap_or_else(|p| p.into_inner()).take();
    if let Some(held) = held {
        end(held);
    }
}

/// The id of the model whose runner is held now.
pub fn held_id() -> Option<String> {
    HELD.lock().unwrap_or_else(|p| p.into_inner()).as_ref().map(|h| h.id.clone())
}
