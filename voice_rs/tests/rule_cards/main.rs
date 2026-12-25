//! rule-cards-voice-intake: the review stage, the target picker, the rules table, staged edits and
//! the Continue chip. Every thread runs on a scripted clock, with its rules file in a temporary
//! config folder named by `LEKO_PILL_CONFIG_DIR` and its own temporary Applications folder.

#[path = "sharing_limits/limit_sharing_form.rs"]
mod limit_sharing_form;
mod resume_chip;
mod rule_descriptions;
mod setup_labels;
mod setup_review;
mod staged_edits;
mod target_intake;
mod viewer_payload;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use leko_core::domain::ProofNow;
use leko_core::models::{Pass, Penalty, Schedule, Seal, Target};
use leko_core::store::native_json::NativeStore;
use leko_core::{Moment, TechnologyManagementRule};
use leko_glide::scoring::Scorer;
use leko_glide::{ChoiceRequest, ChoiceResult, DecisionError, NoulRequest, NoulResult};
use leko_voice::dialog::actions::turn_clock::ScriptedClock;
use leko_voice::dialog::setup::running_apps::FixedRunning;
use leko_voice::dialog::setup::AppCatalog;
use leko_voice::replies::{handle_voice_turn_with_paths, VoiceTurnResult};
use leko_voice::turn_context::TurnContext;
use leko_voice::workers::{SttBackend, TtsBackend};

pub const START: &str = "2026-12-10T14:42:00Z";
const QUESTION_WORDS: &[&str] = &["is", "what", "which", "do", "does", "are", "how"];

/// The temporary config folder every test uses; `LEKO_PILL_CONFIG_DIR` points at it.
pub fn config_root() -> &'static Path {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| {
        let root = std::env::temp_dir().join(format!("leko-rule-cards-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        std::env::set_var("LEKO_PILL_CONFIG_DIR", &root);
        root
    })
}

pub fn start_now() -> ProofNow {
    ProofNow { moment: Moment::parse(START, "UTC".parse().unwrap()).unwrap(), uptime_ms: 3_600_000, boot: "test-boot".into() }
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
            "new_topic"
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

pub struct Said(pub Arc<Mutex<Vec<String>>>);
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

/// One open pill thread on a scripted clock, with a rules file and an Applications folder.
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
        save_rules(&thread.rules, rules);
        thread
    }

    /// Rescans the Applications folder, with the apps named in `running` running.
    pub fn refresh_apps(&mut self, running: &[&str]) {
        let paths = running.iter().map(|name| self.apps_dir.join(format!("{name}.app"))).collect();
        self.ctx.apps = AppCatalog::new(vec![self.apps_dir.clone()], Arc::new(FixedRunning(paths)));
        self.ctx.apps.refresh();
    }

    /// Adds installed apps as (name, bundle id) and rescans.
    pub fn install(&mut self, apps: &[(&str, &str)]) {
        for (name, id) in apps {
            make_app(&self.apps_dir, name, id);
        }
        self.refresh_apps(&[]);
    }

    pub fn turn(&mut self, text: &str) -> VoiceTurnResult {
        let tts = Said(Arc::clone(&self.said));
        let none = Path::new("");
        handle_voice_turn_with_paths(&self.router, &NoStt, &tts, &mut self.ctx, &[], text, &self.rules, none, none).unwrap()
    }

    /// Runs one raw pill footer line the way the footer bridge does; None when it is ignored.
    pub fn pick(&mut self, raw: &str) -> Option<VoiceTurnResult> {
        let line = leko_voice::conversation::footer::line::parse(raw)?;
        let tts = Said(Arc::clone(&self.said));
        let none = Path::new("");
        leko_voice::conversation::footer::turn::run_line(&self.router, &tts, &mut self.ctx, &line, &self.rules, none, none, None).unwrap()
    }

    pub fn say(&mut self, text: &str) -> String {
        self.turn(text).speech.unwrap_or_default()
    }

    /// Says each of `texts` in turn and returns the last reply.
    pub fn walk(&mut self, texts: &[&str]) -> String {
        let mut reply = String::new();
        for text in texts {
            reply = self.say(text);
        }
        reply
    }

    pub fn saved(&self) -> Vec<TechnologyManagementRule> {
        saved(&self.rules)
    }

    /// The structured payload the last reply card carries.
    pub fn payload(&self) -> Option<serde_json::Value> {
        self.ctx.dialog.frame.payload.clone()
    }

    /// The footer of the question the thread has open.
    pub fn footer(&self) -> serde_json::Value {
        leko_voice::conversation::footer_of(&self.ctx)
    }

    /// The option ids of the open question.
    pub fn options(&self) -> Vec<String> {
        let footer = self.footer();
        footer["options"].as_array().map(|list| list.iter().filter_map(|o| o["id"].as_str().map(str::to_string)).collect()).unwrap_or_default()
    }

    /// The labels of the open question's chips.
    pub fn labels(&self) -> Vec<String> {
        let footer = self.footer();
        footer["options"].as_array().map(|list| list.iter().filter_map(|o| o["label"].as_str().map(str::to_string)).collect()).unwrap_or_default()
    }

    /// The footer node that is open, or "-".
    pub fn node(&self) -> String {
        self.footer()["node"].as_str().unwrap_or("-").to_string()
    }
}

pub fn save_rules(path: &Path, rules: Vec<TechnologyManagementRule>) {
    leko_core::store::atomic::save(path, &NativeStore { version: 1, rules }).unwrap();
}

/// The saved rules, or none when there is no rules file.
pub fn saved(path: &Path) -> Vec<TechnologyManagementRule> {
    if !path.exists() {
        return Vec::new();
    }
    leko_core::store::atomic::load(path).unwrap().rules
}

/// An `X.app` folder with an XML `Info.plist` holding its bundle id.
pub fn make_app(folder: &Path, name: &str, bundle_id: &str) -> PathBuf {
    let app = folder.join(format!("{name}.app"));
    std::fs::create_dir_all(app.join("Contents")).unwrap();
    let plist = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\">\n<dict>\n\t<key>CFBundleIdentifier</key>\n\t<string>{bundle_id}</string>\n\t<key>CFBundleName</key>\n\t<string>{name}</string>\n</dict>\n</plist>\n"
    );
    std::fs::write(app.join("Contents/Info.plist"), plist).unwrap();
    app
}

/// An always-on rule named `name` that blocks `sites`.
pub fn site_rule(id: &str, name: &str, sites: &[&str], seal: Seal) -> TechnologyManagementRule {
    TechnologyManagementRule {
        id: id.into(),
        name: name.into(),
        enabled: true,
        target: Target::SpecificWebsites { sites: sites.iter().map(|s| s.to_string()).collect() },
        schedule: Schedule::default(),
        penalty: Some(Penalty::ForceClosePenalty),
        pass: Pass::NoPass,
        seal,
        created_at: START.into(),
        updated_at: START.into(),
    }
}
