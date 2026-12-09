//! A mock glide worker for the wave2 tests: a `/bin/sh` loop that records every request line,
//! can sleep before answering, can crash once, and answers website and custom_rules requests
//! from two files the test controls.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use leko_daemon::evaluate::{DaemonService, EvaluateRequest};
use leko_daemon::workers::{WorkerConfig, WorkerPool};
use serde_json::{json, Value};

pub const ALLOW_WEBSITE: &str = r#"{"verdict":"ALLOW","policy_triggered":null}"#;
pub const BLOCK_WEBSITE: &str = r#"{"verdict":"BLOCK","policy_triggered":"nsfw"}"#;
pub const ALLOW_RULES: &str = r#"{"verdict":"ALLOW","blocked_index":null,"scores":[],"thresholds":[]}"#;

/// One mock worker in its own temp folder.
pub struct MockGlide {
    pub dir: tempfile::TempDir,
    pub bin: PathBuf,
}

impl MockGlide {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path().display().to_string();
        let script = format!(
            "#!/bin/sh\n\
             while IFS= read -r line; do\n\
             \x20 printf '%s\\n' \"$line\" >> '{d}/calls.jsonl'\n\
             \x20 if [ -f '{d}/delay' ]; then sleep \"$(cat '{d}/delay')\"; fi\n\
             \x20 if [ -f '{d}/crash-once' ]; then rm -f '{d}/crash-once'; exit 1; fi\n\
             \x20 case \"$line\" in\n\
             \x20   *'\"mode\":\"custom_rules\"'*) cat '{d}/rules-answer.json' ;;\n\
             \x20   *) cat '{d}/website-answer.json' ;;\n\
             \x20 esac\n\
             done\n"
        );
        let bin = dir.path().join("mock-glide.sh");
        fs::write(&bin, script).unwrap();
        fs::set_permissions(&bin, fs::Permissions::from_mode(0o755)).unwrap();
        let mock = Self { dir, bin };
        mock.answer_website(ALLOW_WEBSITE);
        mock.answer_rules(ALLOW_RULES);
        mock
    }

    fn put(&self, name: &str, text: &str) {
        fs::write(self.dir.path().join(name), format!("{text}\n")).unwrap();
    }

    pub fn answer_website(&self, line: &str) {
        self.put("website-answer.json", line);
    }

    pub fn answer_rules(&self, line: &str) {
        self.put("rules-answer.json", line);
    }

    /// Seconds to sleep before each answer; `None` answers at once.
    pub fn delay(&self, seconds: Option<f64>) {
        match seconds {
            Some(s) => self.put("delay", &format!("{s}")),
            None => {
                let _ = fs::remove_file(self.dir.path().join("delay"));
            }
        }
    }

    /// The next request kills the worker before it answers.
    pub fn crash_once(&self) {
        self.put("crash-once", "1");
    }

    /// Every request line the worker read so far.
    pub fn calls(&self) -> Vec<Value> {
        let raw = fs::read_to_string(self.dir.path().join("calls.jsonl")).unwrap_or_default();
        raw.lines().filter(|l| !l.trim().is_empty()).map(|l| serde_json::from_str(l).unwrap()).collect()
    }

    pub fn calls_in_mode(&self, mode: &str) -> Vec<Value> {
        self.calls().into_iter().filter(|c| c["mode"] == mode).collect()
    }

    pub fn clear_calls(&self) {
        let _ = fs::remove_file(self.dir.path().join("calls.jsonl"));
    }

    pub fn config(&self) -> WorkerConfig {
        WorkerConfig {
            glide_bin: self.bin.clone(),
            glide_ep: "cpu".to_string(),
            glide_model_dir: None,
            glide_warm_file: None,
            idle_timeout: Duration::from_secs(30),
        }
    }

    /// A service with only the nsfw pack on, so each page makes one website call.
    pub fn service_with_nsfw(&self) -> Arc<DaemonService> {
        let path = self.dir.path().join("nsfw-rules.json");
        let pack = leko_core::domain::pack_rule("nsfw", "adult content", "2026-01-01T00:00:00Z");
        leko_core::store::save(&path, &leko_core::store::NativeStore { version: 1, rules: vec![pack] }).unwrap();
        self.service(Some(&path))
    }

    /// A daemon service that scores with this worker, reading rules from `rules_path`.
    pub fn service(&self, rules_path: Option<&Path>) -> Arc<DaemonService> {
        let workers = WorkerPool::new(self.config());
        let runtime = self.dir.path().join("runtime");
        Arc::new(DaemonService::new(workers, runtime, rules_path.map(Path::to_path_buf)))
    }
}

/// A plain evaluate request with page text and no html.
pub fn page(url: &str, title: &str, text: &str) -> EvaluateRequest {
    request(json!({ "url": url, "title": title, "text": text }))
}

/// Any evaluate request from its JSON body, as the HTTP route gets it.
pub fn request(body: Value) -> EvaluateRequest {
    serde_json::from_value(body).unwrap()
}

/// `count` distinct words with no digits, each starting with `prefix`.
pub fn words(prefix: &str, count: usize) -> Vec<String> {
    (0..count)
        .map(|mut n| {
            let mut word = prefix.to_string();
            loop {
                word.push((b'a' + (n % 26) as u8) as char);
                n /= 26;
                if n == 0 {
                    break word;
                }
            }
        })
        .collect()
}

/// A page body of more than 100 bytes and 10 words, so glide gets the text, not the title line.
pub fn body_text(prefix: &str, count: usize) -> String {
    words(prefix, count.max(12)).join(" ")
}
