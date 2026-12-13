//! The Teacher test lab: a temporary support folder, a fake CLI script that records what it was
//! given, a router that gives up on chosen sentences, and one turn through the real turn path.
//! Nothing here touches the real support folder or a real CLI.

use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use leko_glide::scoring::Scorer;
use leko_glide::{ChoiceRequest, ChoiceResult, DecisionError, NoulRequest, NoulResult};
use leko_voice::replies::{handle_voice_turn_cancellable, VoiceTurnResult};
use leko_voice::workers::{SttBackend, TtsBackend};
use serde_json::{json, Value};

use crate::scripted_thread::{config_root, KeywordRouter, Thread};

/// A sentence the local router gives up on, so the Teacher is asked.
pub const UNSUPPORTED: &str = "what is the capital of France";
/// A sentence the local router calls gibberish.
pub const MUMBLE: &str = "mumble zorp blarg";
const OUT_OF_SCOPE: [&str; 3] = ["capital", "mumble", "zorp"];

/// Gives up on the sentences above and leaves every other choice to the keyword router.
#[derive(Default)]
pub struct ScriptRouter {
    pub inner: KeywordRouter,
}

impl Scorer for ScriptRouter {
    fn score_choice(&self, req: &ChoiceRequest) -> Result<ChoiceResult, DecisionError> {
        let text = req.state.rsplit("Latest words: ").next().unwrap_or(&req.state).to_lowercase();
        let has = |key: &str| req.options.iter().any(|(k, _)| k == key);
        let pick = if has("out_of_scope_or_gibberish") && has("in_scope_blocker_or_habits") && OUT_OF_SCOPE.iter().any(|w| text.contains(w)) {
            "out_of_scope_or_gibberish"
        } else if has("unsupported_feature_request") && has("gibberish_or_aborted") {
            if text.contains("mumble") { "gibberish_or_aborted" } else { "unsupported_feature_request" }
        } else {
            return self.inner.score_choice(req);
        };
        let mut probabilities = BTreeMap::new();
        for (key, _) in &req.options {
            probabilities.insert(key.clone(), if key == pick { 0.90 } else { 0.10 / ((req.options.len() - 1).max(1) as f64) });
        }
        Ok(ChoiceResult { predicted: pick.to_string(), probabilities, margin: 0.80, latency_ms: 0.0 })
    }

    fn score_noul(&self, req: &NoulRequest) -> Result<NoulResult, DecisionError> {
        self.inner.score_noul(req)
    }
}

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

pub struct Lab {
    pub thread: Thread,
    pub router: ScriptRouter,
    pub support: PathBuf,
    pub log: PathBuf,
    pub fake: PathBuf,
    pub rec: PathBuf,
    _dir: tempfile::TempDir,
}

fn script(rec: &Path) -> String {
    let r = rec.display();
    format!(
        "#!/bin/sh\necho x >> \"{r}/calls\"\ncat > \"{r}/stdin\"\nprintf '%s\\n' \"$@\" > \"{r}/argv\"\npwd -P > \"{r}/cwd\"\nenv > \"{r}/env\"\n\
         [ -f \"{r}/slow\" ] && {{ sleep 20 & echo $! > \"{r}/helper.pid\"; sleep 20; }}\n\
         cat \"{r}/reply.out\" 2>/dev/null\n[ -f \"{r}/code\" ] && exit \"$(cat \"{r}/code\")\"\nexit 0\n"
    )
}

impl Lab {
    /// A lab whose Teacher is on, with the fake CLI named in `teacher.toml` and a grader that waits.
    pub fn new() -> Lab {
        let dir = tempfile::tempdir_in(config_root()).unwrap();
        if std::env::var_os("LEKO_GLIDE_MSI_DIR").is_none() {
            std::env::set_var("LEKO_GLIDE_MSI_DIR", dir.path().join("glide"));
        }
        let (support, rec) = (dir.path().join("support"), dir.path().join("rec"));
        std::fs::create_dir_all(&support).unwrap();
        std::fs::create_dir_all(&rec).unwrap();
        let fake = dir.path().join("fake-cli");
        std::fs::write(&fake, script(&rec)).unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        let lab = Lab { thread: Thread::open(), router: ScriptRouter::default(), log: support.join("decision_log.jsonl"), support, fake, rec, _dir: dir };
        lab.toml("");
        lab.reply(&json!({"kind": "answer", "text": "It's {local_time}.", "confidence": 0.9}));
        lab
    }

    /// Writes `teacher.toml`: the fake CLI, a short search path, a grader that waits, then `extra`.
    pub fn toml(&self, extra: &str) {
        let own = if extra.contains("command =") { String::new() } else { format!("command = \"{}\"\n", self.fake.display()) };
        let idle = if extra.contains("grader_idle_ms") { "" } else { "grader_idle_ms = 3600000\n" };
        let base = format!("{own}path = \"/usr/bin:/bin\"\n{idle}");
        std::fs::write(self.support.join("teacher.toml"), format!("{base}{extra}\n")).unwrap();
    }

    /// What the fake CLI prints: the agreed json inside the result field.
    pub fn reply(&self, value: &Value) {
        self.raw_out(&json!({"result": value.to_string()}).to_string());
    }

    pub fn raw_out(&self, text: &str) {
        std::fs::write(self.rec.join("reply.out"), text).unwrap();
    }

    /// Makes the fake CLI sleep 20 seconds with a helper process, or exit with `code`.
    pub fn slow(&self) {
        std::fs::write(self.rec.join("slow"), "1").unwrap();
    }

    pub fn exit_code(&self, code: i32) {
        std::fs::write(self.rec.join("code"), code.to_string()).unwrap();
    }

    /// How many times the fake CLI was started.
    pub fn calls(&self) -> usize {
        std::fs::read_to_string(self.rec.join("calls")).unwrap_or_default().lines().count()
    }

    /// A file the fake CLI recorded, or empty text.
    pub fn recorded(&self, name: &str) -> String {
        std::fs::read_to_string(self.rec.join(name)).unwrap_or_default()
    }

    pub fn run(&mut self, text: &str) -> VoiceTurnResult {
        self.try_run(text, None).unwrap()
    }

    pub fn try_run(&mut self, text: &str, cancel: Option<&AtomicBool>) -> Result<VoiceTurnResult, DecisionError> {
        let tts = Said(Arc::clone(&self.thread.said));
        let none = Path::new("");
        handle_voice_turn_cancellable(&self.router, &NoStt, &tts, &mut self.thread.ctx, &[], text, &self.thread.rules, none, &self.log, cancel)
    }

    /// What Maeve said to a turn.
    pub fn say(&mut self, text: &str) -> String {
        self.run(text).speech.unwrap_or_default()
    }

    pub fn file(&self, name: &str) -> String {
        std::fs::read_to_string(self.support.join(name)).unwrap_or_default()
    }

    pub fn put(&self, name: &str, text: &str) {
        std::fs::write(self.support.join(name), text).unwrap();
    }

    /// The rows of a jsonl file in the support folder that read.
    pub fn rows_of(&self, name: &str) -> Vec<Value> {
        self.file(name).lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).collect()
    }

    pub fn queue(&self) -> Vec<Value> {
        self.rows_of("teacher_queue.jsonl")
    }

    pub fn log_rows(&self) -> Vec<Value> {
        self.rows_of("decision_log.jsonl")
    }

    pub fn playbook(&self) -> String {
        self.file("learned_playbook.toml")
    }

    pub fn dir(&self) -> &Path {
        &self.support
    }
}
