//! A temporary support folder with a decision log path, a playbook file in it, and one turn
//! through the real turn path. Every path is inside the temporary folder.

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use leko_core::domain::ProofNow;
use leko_core::models::Seal;
use leko_core::store::native_json::NativeStore;
use leko_core::{Moment, TechnologyManagementRule};
use leko_voice::dialog::actions::turn_clock::ScriptedClock;
use leko_voice::playbook::turn_log::{read_row, Row};
use leko_voice::replies::{handle_voice_turn_with_paths, VoiceTurnResult};
use leko_voice::workers::{SttBackend, TtsBackend};

use crate::scripted_thread::{config_root, site_rule, Thread};

struct NoStt;
impl SttBackend for NoStt {
    fn transcribe_primary(&self, _: &[f32]) -> Result<String, String> {
        Ok(String::new())
    }
    fn is_loaded(&self) -> bool {
        false
    }
    fn unload(&self) {}
}

struct Said(Arc<Mutex<Vec<String>>>);
impl TtsBackend for Said {
    fn speak(&self, text: &str) -> Result<(), String> {
        self.0.lock().unwrap().push(text.to_string());
        Ok(())
    }
    fn is_loaded(&self) -> bool {
        false
    }
    fn unload(&self) {}
}

pub struct Setup {
    pub thread: Thread,
    pub support: PathBuf,
    pub log: PathBuf,
    pub book: PathBuf,
    _dir: tempfile::TempDir,
}

/// A rule that blocks YouTube, with this seal.
pub fn youtube(seal: Seal) -> TechnologyManagementRule {
    let mut rule = site_rule("yt", "Block YouTube", &["youtube.com"], true);
    rule.seal = seal;
    rule
}

impl Setup {
    pub fn with(rules: Vec<TechnologyManagementRule>) -> Setup {
        let dir = tempfile::tempdir_in(config_root()).unwrap();
        let support = dir.path().join("support");
        std::fs::create_dir_all(&support).unwrap();
        let thread = Thread::with(rules);
        Setup { thread, log: support.join("decision_log.jsonl"), book: support.join("learned_playbook.toml"), support, _dir: dir }
    }

    pub fn open() -> Setup {
        Setup::with(Vec::new())
    }

    /// Sets the thread's clock to this moment (UTC).
    pub fn at(&mut self, iso: &str) {
        let now = ProofNow { moment: Moment::parse(iso, "UTC".parse().unwrap()).unwrap(), uptime_ms: 3_600_000, boot: "test-boot".into() };
        self.thread.ctx.clock = Arc::new(ScriptedClock::new(now));
    }

    pub fn write_book(&self, text: &str) {
        std::fs::write(&self.book, text).unwrap();
    }

    pub fn book_text(&self) -> String {
        std::fs::read_to_string(&self.book).unwrap()
    }

    pub fn save_rules(&self, rules: Vec<TechnologyManagementRule>) {
        leko_core::store::atomic::save(&self.thread.rules, &NativeStore { version: 1, rules }).unwrap();
    }

    /// One turn through the real turn path with the decision log in the support folder.
    pub fn run(&mut self, text: &str) -> VoiceTurnResult {
        let tts = Said(Arc::clone(&self.thread.said));
        let none = Path::new("");
        handle_voice_turn_with_paths(&self.thread.router, &NoStt, &tts, &mut self.thread.ctx, &[], text, &self.thread.rules, none, &self.log).unwrap()
    }

    pub fn say(&mut self, text: &str) -> String {
        self.run(text).speech.unwrap_or_default()
    }

    /// How many times the router has been asked.
    pub fn calls(&self) -> usize {
        self.thread.router.calls.load(Ordering::SeqCst)
    }

    /// The decision log rows written so far.
    pub fn rows(&self) -> Vec<Row> {
        std::fs::read_to_string(&self.log).unwrap_or_default().lines().filter_map(read_row).collect()
    }
}
