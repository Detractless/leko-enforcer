//! One scripted pill thread for the flow and text turn tests, plus a lock that keeps tests from
//! sharing the words in use (the live words and the newest footer are process wide).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use leko_core::domain::ProofNow;
use leko_core::models::{Pass, Penalty, Schedule, Seal, Target};
use leko_core::store::native_json::NativeStore;
use leko_core::{Moment, TechnologyManagementRule};
use leko_glide::scoring::Scorer;
use leko_glide::{ChoiceRequest, ChoiceResult, DecisionError, NoulRequest, NoulResult};
use leko_voice::dialog::actions::turn_clock::ScriptedClock;
use leko_voice::dialog::setup::running_apps::FixedRunning;
use leko_voice::dialog::setup::AppCatalog;
use leko_voice::dialog::spec::dialogue_flow::text_turn;
use leko_voice::replies::{handle_voice_turn_with_paths, VoiceTurnResult};
use leko_voice::turn_context::TurnContext;
use leko_voice::workers::{SttBackend, TtsBackend};

const QUESTION_WORDS: &[&str] = &["is", "what", "which", "do", "does", "are", "how"];
const FOLLOW_WORDS: &[&str] = &["it", "that", "too", "make", "undo", "also", "remove", "seal", "lock"];

/// Held for a whole test: the words in use and the newest footer belong to one test at a time.
pub fn serial() -> MutexGuard<'static, ()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(())).lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// A temporary config folder for the whole run; `LEKO_PILL_CONFIG_DIR` points at it.
pub fn config_root() -> &'static Path {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| {
        let root = std::env::temp_dir().join(format!("leko-dialogue-spec-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        std::env::set_var("LEKO_PILL_CONFIG_DIR", &root);
        root
    })
}

pub fn start_now() -> ProofNow {
    ProofNow {
        moment: Moment::parse("2026-12-10T14:42:00Z", "UTC".parse().unwrap()).unwrap(),
        uptime_ms: 3_600_000,
        boot: "test-boot".into(),
    }
}

/// A router that reads the latest words: questions inspect, everything else changes.
#[derive(Default)]
pub struct KeywordRouter {
    pub calls: AtomicUsize,
}

impl Scorer for KeywordRouter {
    fn score_choice(&self, req: &ChoiceRequest) -> Result<ChoiceResult, DecisionError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let text = req.state.rsplit("Latest words: ").next().unwrap_or(&req.state).to_lowercase();
        let words: Vec<&str> = text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
        let has = |key: &str| req.options.iter().any(|(k, _)| k == key);
        let pick = if has("new_topic") {
            if words.iter().any(|w| FOLLOW_WORDS.contains(w)) { "changes_current" } else { "new_topic" }
        } else if has("in_scope_blocker_or_habits") {
            "in_scope_blocker_or_habits"
        } else if has("change_state") && has("inspect_state") {
            if words.first().is_some_and(|w| QUESTION_WORDS.contains(w)) { "inspect_state" } else { "change_state" }
        } else if has("list_rules") {
            if words.iter().any(|w| *w == "rules") { "list_rules" } else { "check_blocked_status" }
        } else {
            req.options[0].0.as_str()
        };
        let mut probabilities = BTreeMap::new();
        for (key, _) in &req.options {
            probabilities.insert(key.clone(), if key == pick { 0.90 } else { 0.10 / ((req.options.len() - 1).max(1) as f64) });
        }
        Ok(ChoiceResult { predicted: pick.to_string(), probabilities, margin: 0.80, latency_ms: 0.0 })
    }

    fn score_noul(&self, _req: &NoulRequest) -> Result<NoulResult, DecisionError> {
        Ok(NoulResult { noul: 0.1, confidence: 0.8, latency_ms: 0.0 })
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

/// A rule named `name` that blocks `sites`, on or off, with no seal.
pub fn site_rule(id: &str, name: &str, sites: &[&str], enabled: bool) -> TechnologyManagementRule {
    let stamp = "2026-12-10T14:42:00Z";
    TechnologyManagementRule {
        id: id.into(),
        name: name.into(),
        enabled,
        target: Target::SpecificWebsites { sites: sites.iter().map(|s| s.to_string()).collect() },
        schedule: Schedule::default(),
        penalty: Some(Penalty::ForceClosePenalty),
        pass: Pass::NoPass,
        seal: Seal::NoSeal,
        created_at: stamp.into(),
        updated_at: stamp.into(),
    }
}

/// One open pill thread on a scripted clock, with a rules file and an Applications folder in a
/// temporary folder.
pub struct Thread {
    pub ctx: TurnContext,
    pub router: KeywordRouter,
    pub said: Arc<Mutex<Vec<String>>>,
    pub rules: PathBuf,
    pub apps_dir: PathBuf,
    _dir: tempfile::TempDir,
}

impl Thread {
    /// A thread with no rules file yet.
    pub fn open() -> Thread {
        let dir = tempfile::tempdir_in(config_root()).unwrap();
        let rules = dir.path().join("rules.json");
        let apps_dir = dir.path().join("Applications");
        std::fs::create_dir_all(&apps_dir).unwrap();
        let mut ctx = TurnContext::default();
        ctx.clock = Arc::new(ScriptedClock::new(start_now()));
        let mut thread = Thread { ctx, router: KeywordRouter::default(), said: Arc::default(), rules, apps_dir, _dir: dir };
        thread.refresh_apps(&[]);
        thread
    }

    /// A thread with these rules saved.
    pub fn with(rules: Vec<TechnologyManagementRule>) -> Thread {
        let thread = Thread::open();
        leko_core::store::atomic::save(&thread.rules, &NativeStore { version: 1, rules }).unwrap();
        thread
    }

    /// Rescans the Applications folder, with the apps named in `running` running.
    pub fn refresh_apps(&mut self, running: &[&str]) {
        let paths = running.iter().map(|name| self.apps_dir.join(format!("{name}.app"))).collect();
        self.ctx.apps = AppCatalog::new(vec![self.apps_dir.clone()], Arc::new(FixedRunning(paths)));
        self.ctx.apps.refresh();
    }

    /// Adds installed apps as (name, bundle id), then rescans with `running` running.
    pub fn install(&mut self, apps: &[(&str, &str)], running: &[&str]) {
        for (name, id) in apps {
            let folder = self.apps_dir.join(format!("{name}.app/Contents"));
            std::fs::create_dir_all(&folder).unwrap();
            let plist = format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\">\n<dict>\n\t<key>CFBundleIdentifier</key>\n\t<string>{id}</string>\n\t<key>CFBundleName</key>\n\t<string>{name}</string>\n</dict>\n</plist>\n"
            );
            std::fs::write(folder.join("Info.plist"), plist).unwrap();
        }
        self.refresh_apps(running);
    }

    pub fn turn(&mut self, text: &str) -> VoiceTurnResult {
        let tts = Said(Arc::clone(&self.said));
        let none = Path::new("");
        handle_voice_turn_with_paths(&self.router, &NoStt, &tts, &mut self.ctx, &[], text, &self.rules, none, none).unwrap()
    }

    /// Speaks `text` and returns Maeve's reply.
    pub fn say(&mut self, text: &str) -> String {
        self.turn(text).speech.unwrap_or_default()
    }

    /// A tap or typed text through the shared text turn. None when the node is no longer open.
    pub fn pick(&mut self, node: Option<&str>, text: &str) -> Option<String> {
        let tts = Said(Arc::clone(&self.said));
        let none = Path::new("");
        text_turn::run(&self.router, &tts, &mut self.ctx, node, text, &self.rules, none, none, None)
            .unwrap()
            .map(|result| result.speech.unwrap_or_default())
    }

    /// The saved rules, or none when there is no rules file.
    pub fn saved(&self) -> Vec<TechnologyManagementRule> {
        if !self.rules.exists() {
            return Vec::new();
        }
        leko_core::store::atomic::load(&self.rules).unwrap().rules
    }

    /// The node the thread has open.
    pub fn open_node(&self) -> Option<String> {
        self.ctx.dialog.frame.open.clone()
    }
}
