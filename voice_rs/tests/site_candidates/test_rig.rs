//! Shared set-up: a scripted pill thread, a fixture page log under a temporary runtime folder
//! (never the real log), a forced front app, and a speaker that only records.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use leko_voice::dialog::candidates::front_app::{self, Forced};
use leko_voice::workers::TtsBackend;

#[path = "../dialogue_spec/scripted_thread.rs"]
pub mod scripted_thread;

pub use scripted_thread::{serial, Thread};

/// Chrome, a browser Leko knows.
pub const CHROME: &str = "com.google.Chrome";

/// A temporary runtime folder that `WAE_RUNTIME_DIR` points at until it is dropped.
pub struct Runtime {
    dir: tempfile::TempDir,
}

impl Runtime {
    /// A folder with no log in it.
    pub fn empty() -> Runtime {
        let dir = tempfile::tempdir().unwrap();
        std::env::set_var("WAE_RUNTIME_DIR", dir.path());
        Runtime { dir }
    }

    /// A folder whose log holds one row per (url, domain) pair, oldest first.
    pub fn with_rows(rows: &[(&str, &str)]) -> Runtime {
        let runtime = Runtime::empty();
        let text: String = rows.iter().map(|(url, domain)| row_line(url, domain)).collect();
        std::fs::write(runtime.log(), text).unwrap();
        runtime
    }

    /// A folder whose log holds one https page row per domain, oldest first.
    pub fn with_pages(domains: &[&str]) -> Runtime {
        let rows: Vec<(String, &str)> = domains.iter().map(|d| (format!("https://{d}/watch"), *d)).collect();
        let rows: Vec<(&str, &str)> = rows.iter().map(|(url, d)| (url.as_str(), *d)).collect();
        Runtime::with_rows(&rows)
    }

    pub fn log(&self) -> PathBuf {
        self.dir.path().join("evaluations.jsonl")
    }

    pub fn path(&self) -> &Path {
        self.dir.path()
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        std::env::remove_var("WAE_RUNTIME_DIR");
    }
}

/// One log line the way the daemon writes it.
pub fn row_line(url: &str, domain: &str) -> String {
    format!("{{\"url\":\"{url}\",\"domain\":\"{domain}\",\"verdict\":\"allow\",\"blocked\":false}}\n")
}

/// A browser (or none) in front of everything, for this thread, until the guard drops.
pub fn in_front(bundle: Option<&str>) -> Forced {
    front_app::force(bundle)
}

/// A speaker that remembers what it was asked to say.
#[derive(Default)]
pub struct Recorder(pub Arc<Mutex<Vec<String>>>);

impl TtsBackend for Recorder {
    fn speak(&self, text: &str) -> Result<(), String> {
        self.0.lock().unwrap().push(text.to_string());
        Ok(())
    }
    fn is_loaded(&self) -> bool {
        false
    }
    fn unload(&self) {}
}

/// A thread waiting at "Which website should I block?".
pub fn at_site_question() -> Thread {
    let mut thread = Thread::open();
    thread.say("Do I have any rules?");
    thread.say("Yes");
    thread.say("websites");
    thread.say("specific websites");
    assert_eq!(thread.open_node().as_deref(), Some("pick_site"), "the website question is open");
    thread
}

/// Writes `text` to `name` inside `dir` and returns the path.
pub fn list_in(dir: &Path, name: &str, text: &[u8]) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    path
}
