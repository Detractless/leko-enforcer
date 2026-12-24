//! Set-up for the local model pick tests: a made-up list of two models, tiny model folders that pass
//! the file check, a settings file and a stand-in worker script. Everything lives in one temp folder.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use leko_core::model_catalog::Catalog;
use leko_voice::model_choice::picked_model::{set_wanted, use_where, Where};
use serde_json::{json, Value};

const SHA: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const REV: &str = "89abcdef0123456789abcdef0123456789abcdef";

/// The made-up list: Qwen 4 and Tiny 2, each in a folder of its own.
fn list_text() -> String {
    [("qwen-4", "Qwen 4"), ("tiny-2", "Tiny 2")]
        .iter()
        .map(|(id, name)| format!("[[model]]\nid = \"{id}\"\nname = \"{name}\"\nrepo = \"made/up\"\nrevision = \"{REV}\"\nfolder = \"{id}\"\nkind = \"route\"\n[[model.file]]\nname = \"model.onnx\"\nbytes = 4\nsha256 = \"{SHA}\"\n"))
        .collect()
}

/// A folder the engine's own file check accepts; the weights are four bytes of nothing.
pub fn tiny_model(dir: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    let files = [
        ("tokenizer.json", "{}".to_string(), "tokenizer"),
        ("decision_config.json", r#"{"format_version":1,"backbone":"b","pooling":"mean","max_len":8,"trunc_head":2,"temperature":1.0,"model_name":"m","codes":["a"]}"#.to_string(), "config"),
        ("model.onnx", "nope".to_string(), "model"),
    ];
    let mut entries = Vec::new();
    for (name, text, role) in files {
        std::fs::write(dir.join(name), &text).unwrap();
        let sha = leko_glide::sha256_file(&dir.join(name)).unwrap();
        entries.push(format!(r#""{name}":{{"role":"{role}","bytes":{},"sha256":"{sha}"}}"#, text.len()));
    }
    std::fs::write(dir.join("manifest.json"), format!(r#"{{"format_version":1,"model_name":"m","files":{{{}}}}}"#, entries.join(","))).unwrap();
}

/// A temp world: the places the voice service looks in are swapped for it until it is dropped.
pub struct Pick {
    pub root: tempfile::TempDir,
    pub config: PathBuf,
    _one_at_a_time: MutexGuard<'static, ()>,
}

/// The places and the wanted folder are shared by the whole process, so a world is held by one test.
fn one_at_a_time() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|p| p.into_inner())
}

impl Pick {
    pub fn new() -> Pick {
        let held = one_at_a_time();
        let root = tempfile::tempdir().unwrap();
        let (models, instant) = (root.path().join("models"), root.path().join("instant"));
        std::fs::create_dir_all(&models).unwrap();
        tiny_model(&instant);
        use_where(Some(Where { catalog: Catalog::parse(&list_text()).unwrap(), models_dir: models, instant_dir: instant }));
        set_wanted(None);
        Pick { config: root.path().join("pill-config.json"), root, _one_at_a_time: held }
    }

    /// The folder of a listed model.
    pub fn folder(&self, id: &str) -> PathBuf {
        self.root.path().join("models").join(id)
    }

    /// Puts the files of a listed model on this made-up Mac.
    pub fn install(&self, id: &str) {
        tiny_model(&self.folder(id));
    }

    /// Takes the files of a listed model away.
    pub fn remove(&self, id: &str) {
        std::fs::remove_dir_all(self.folder(id)).unwrap();
    }

    /// Writes the settings file with a list that shows Instant, the listed models given as
    /// (id, name, state) and Claude.
    pub fn put(&self, chosen: &str, added: &[(&str, &str, &str)], extra: Value) {
        let mut rows = vec![json!({"id": "instant", "name": "Instant", "group": "device", "state": "ready"})];
        rows.extend(added.iter().map(|(id, name, state)| json!({"id": id, "name": name, "group": "device", "state": state})));
        rows.push(json!({"id": "claude", "name": "Claude", "group": "tool", "state": "ready"}));
        let mut cfg = json!({"theme": "dark", "chosenModel": chosen, "modelList": rows, "custom": {"keep": 1}});
        for (k, v) in extra.as_object().cloned().unwrap_or_default() {
            cfg[k] = v;
        }
        std::fs::write(&self.config, cfg.to_string()).unwrap();
    }

    /// Changes the saved state of one row of the list.
    pub fn set_state(&self, id: &str, state: &str) {
        let mut cfg = self.disk();
        for row in cfg["modelList"].as_array_mut().unwrap().iter_mut().filter(|r| r["id"] == id) {
            row["state"] = json!(state);
        }
        std::fs::write(&self.config, cfg.to_string()).unwrap();
    }

    pub fn disk(&self) -> Value {
        serde_json::from_str(&std::fs::read_to_string(&self.config).unwrap()).unwrap()
    }

    pub fn raw(&self) -> String {
        std::fs::read_to_string(&self.config).unwrap()
    }

    /// A stand-in worker: logs the arguments of each start to `<script>.starts`, then answers every
    /// line with one fixed choice until it is stopped.
    pub fn worker_script(&self) -> PathBuf {
        let script = self.root.path().join("stand-in-glide.sh");
        let body = "#!/bin/sh\necho \"$@\" >> \"$0.starts\"\nwhile IFS= read -r line; do\n  echo '{\"predicted\":\"change_state\",\"probabilities\":{\"change_state\":0.9,\"inspect_state\":0.1},\"margin\":0.8,\"latency_ms\":1.0}'\ndone\n";
        std::fs::write(&script, body).unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        script
    }
}

impl Drop for Pick {
    fn drop(&mut self) {
        use_where(None);
        set_wanted(None);
    }
}

/// The argument lines of every start of a stand-in worker, oldest first.
pub fn starts(script: &Path) -> Vec<String> {
    std::fs::read_to_string(format!("{}.starts", script.display())).map(|s| s.lines().map(str::to_string).collect()).unwrap_or_default()
}

/// How many processes of the stand-in worker are alive right now.
pub fn alive(script: &Path) -> usize {
    let out = std::process::Command::new("ps").args(["-axo", "command"]).output().unwrap();
    String::from_utf8_lossy(&out.stdout).lines().filter(|l| l.contains(&script.display().to_string())).count()
}
