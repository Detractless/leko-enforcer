//! The stand-ins for the download tests: a worker that is a shell script, a made-up model list,
//! and a bar that only writes down the events it gets. Everything lives in a temporary folder.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use leko_core::model_catalog::Catalog;
use leko_voice::model_choice::downloads::add_models::Activity;
use leko_voice::model_choice::downloads::{Config, Downloads};
use serde_json::Value;
use sha2::{Digest, Sha256};

pub const LIST: &str = r#"
[[model]]
id = "tiny"
name = "Tiny"
repo = "owner/tiny"
revision = "89abcdef0123456789abcdef0123456789abcdef"
folder = "tiny-route"
kind = "route"
[[model.file]]
name = "model.onnx"
bytes = 850000000
sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"

[[model]]
id = "small"
name = "Small"
repo = "owner/small"
revision = "89abcdef0123456789abcdef0123456789abcdef"
folder = "small-route"
kind = "route"
[[model.file]]
name = "model.onnx"
bytes = 1540000000
sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
"#;

/// An event as the bar got it, with the saved list as it was at that moment.
#[derive(Clone, Debug)]
pub struct Seen {
    pub at: Instant,
    pub event: Value,
    pub list: Vec<(String, String)>,
}

pub struct Rig {
    pub tmp: tempfile::TempDir,
    pub downloads: Downloads,
    pub seen: Arc<Mutex<Vec<Seen>>>,
}

pub fn list_of(settings: &Path) -> Vec<(String, String)> {
    let Ok(raw) = std::fs::read_to_string(settings) else { return Vec::new() };
    let cfg: Value = serde_json::from_str(&raw).unwrap_or(Value::Null);
    cfg["modelList"].as_array().map(|a| a.iter().map(|e| (e["id"].as_str().unwrap_or("").to_string(), e["state"].as_str().unwrap_or("").to_string())).collect()).unwrap_or_default()
}

/// Writes an executable shell script. `$1` is the model id.
pub fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

impl Rig {
    /// `worker` is the path of the stand-in (it may not exist).
    pub fn new(tmp: tempfile::TempDir, worker: PathBuf) -> Rig {
        let settings = tmp.path().join("pill-config.json");
        let seen: Arc<Mutex<Vec<Seen>>> = Arc::new(Mutex::new(Vec::new()));
        let activity = Arc::new(Mutex::new(Activity::default()));
        let (log, file) = (seen.clone(), settings.clone());
        let downloads = Downloads::new(Config {
            worker,
            catalog: Catalog::parse(LIST).unwrap(),
            settings,
            models_dir: tmp.path().join("models"),
            device_dir: tmp.path().join("no-device-model"),
            look: Box::new(|_| false),
            emit: Box::new(move |event| log.lock().unwrap().push(Seen { at: Instant::now(), event, list: list_of(&file) })),
            activity,
        });
        Rig { tmp, downloads, seen }
    }

    pub fn settings(&self) -> PathBuf { self.tmp.path().join("pill-config.json") }
    pub fn models(&self) -> PathBuf { self.tmp.path().join("models") }
    pub fn events(&self) -> Vec<Seen> { self.seen.lock().unwrap().clone() }

    /// The ends so far: (id, status) of every last event.
    pub fn ends(&self) -> Vec<(String, String)> {
        self.events().iter().filter_map(|s| Some((s.event["id"].as_str()?.to_string(), s.event["status"].as_str()?.to_string()))).collect()
    }
}

/// Polls until `check` is true, or fails the test after `secs` seconds.
pub fn wait_until(what: &str, secs: u64, check: impl Fn() -> bool) {
    let start = Instant::now();
    while !check() {
        assert!(start.elapsed() < Duration::from_secs(secs), "waited {secs}s for: {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// True while the process exists.
pub fn alive(pid: &str) -> bool {
    std::process::Command::new("kill").args(["-0", pid]).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success())
}

/// A model folder the engine's own file check accepts (the weights are four bytes of nothing).
pub fn good_folder(dir: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    let files = [
        ("tokenizer.json", "{}".to_string(), "tokenizer"),
        ("decision_config.json", r#"{"format_version":1,"backbone":"b","pooling":"mean","max_len":8,"trunc_head":2,"temperature":1.0,"model_name":"m","codes":["a"]}"#.to_string(), "config"),
        ("model.onnx", "nope".to_string(), "model"),
    ];
    let mut entries = Vec::new();
    for (name, text, role) in files {
        std::fs::write(dir.join(name), &text).unwrap();
        let sha: String = Sha256::digest(text.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
        entries.push(format!(r#""{name}":{{"role":"{role}","bytes":{},"sha256":"{sha}"}}"#, text.len()));
    }
    std::fs::write(dir.join("manifest.json"), format!(r#"{{"format_version":1,"model_name":"m","files":{{{}}}}}"#, entries.join(","))).unwrap();
}
