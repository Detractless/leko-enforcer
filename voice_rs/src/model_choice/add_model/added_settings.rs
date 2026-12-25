//! The call settings of an added model: the `custom` backend of the policy with the helper
//! program as its command and `ask <id>` as its words. The folder of the list is always passed, so
//! the helper never guesses it. The harness then talks to it like to Claude, Codex or Gemini.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use leko_core::model_catalog::added_list::AddedEntry;
use toml::{Table, Value};

use super::Helper;
use crate::teacher::settings::{resolve, Settings};
use crate::teacher::{cli_finder, policy};

/// How long a turn waits for a local model, in milliseconds.
pub const LOCAL_LIMIT_MS: u64 = 20_000;

static LIMIT: Mutex<Option<u64>> = Mutex::new(None);

/// Shortens the wait for a test; `None` brings the real one back.
pub fn use_local_limit(ms: Option<u64>) {
    *LIMIT.lock().unwrap_or_else(|p| p.into_inner()) = ms;
}

fn local_limit_ms() -> u64 {
    LIMIT.lock().unwrap_or_else(|p| p.into_inner()).unwrap_or(LOCAL_LIMIT_MS)
}

/// The settings and the helper path for one added model, or None when the helper is not found.
pub fn settings_for(entry: &AddedEntry, list_dir: &Path, helper: &Helper) -> Option<(Settings, PathBuf)> {
    let mut args: Vec<Value> = ["ask", entry.id.as_str(), "--support-dir"].iter().map(|a| Value::String(a.to_string())).collect();
    args.push(Value::String(list_dir.to_string_lossy().into_owned()));
    args.extend(helper.extra.iter().cloned().map(Value::String));
    let mut file = Table::new();
    file.insert("cli_backend".to_string(), Value::String("custom".to_string()));
    file.insert("command".to_string(), Value::String(helper.exe.to_string_lossy().into_owned()));
    file.insert("args".to_string(), Value::Array(args));
    file.insert("env_allow".to_string(), Value::Array(["HOME", "USER"].iter().map(|k| Value::String(k.to_string())).collect()));
    // A model on this Mac may still be loading, so it gets longer than a cloud model's 8 seconds.
    if entry.is_local() {
        file.insert("live_timeout_ms".to_string(), Value::Integer(local_limit_ms() as i64));
    }
    let settings = resolve(policy::compiled(), Some(&file)).ok()?;
    let cli = cli_finder::find(&settings)?;
    Some((settings, cli))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_helper_is_the_command_and_the_id_is_its_word() {
        let entry = AddedEntry { id: "own-x".into(), name: "X".into(), kind: "key".into(), fields: json!({}).as_object().unwrap().clone() };
        let helper = Helper { exe: PathBuf::from("/bin/sh"), extra: vec!["--key-tool".into(), "/k".into()] };
        let (settings, cli) = settings_for(&entry, Path::new("/s dir"), &helper).unwrap();
        assert_eq!(cli, PathBuf::from("/bin/sh"));
        assert_eq!(settings.args, ["ask", "own-x", "--support-dir", "/s dir", "--key-tool", "/k"]);
        assert!(settings_for(&entry, Path::new("/s"), &Helper { exe: PathBuf::from("/no/such/helper"), extra: vec![] }).is_none());
    }
}
