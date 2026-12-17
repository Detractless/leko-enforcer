//! setup-aware-dialogue-and-actions: Maeve answers and acts from a real setup. Every thread
//! runs on a scripted clock, with its rules file in a temporary config folder named by
//! `LEKO_PILL_CONFIG_DIR` and its own temporary Applications folder.

mod apps;
mod follow_ups;
mod frame;
mod limit_sharing;
mod open_questions;
mod rule_names;
mod slots;
mod snapshot;
mod store_safety;
mod turn_off;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use chrono::{DateTime, Duration, Utc};
use leko_core::domain::ProofNow;
use leko_core::models::{Pass, Penalty, Schedule, Seal, Target, TimeBasedSchedule};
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
pub const COUNTDOWN: Seal = Seal::CountdownSeal { wait_seconds: 600, unseal_requested_at: None };
const QUESTION_WORDS: &[&str] = &["is", "what", "which", "do", "does", "are", "how"];
const FOLLOW_WORDS: &[&str] = &["it", "that", "too", "make", "undo", "also", "remove"];

/// The temporary config folder every test uses; `LEKO_PILL_CONFIG_DIR` points at it.
pub fn config_root() -> &'static Path {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| {
        let root = std::env::temp_dir().join(format!("leko-setup-dialogue-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        std::env::set_var("LEKO_PILL_CONFIG_DIR", &root);
        root
    })
}

pub fn start_now() -> ProofNow {
    ProofNow { moment: Moment::parse(START, "UTC".parse().unwrap()).unwrap(), uptime_ms: 3_600_000, boot: "test-boot".into() }
}

/// `START` moved by `secs`, as RFC 3339 text.
pub fn at(secs: i64) -> String {
    (start_now().moment.utc + Duration::seconds(secs)).to_rfc3339()
}

pub fn time(text: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(text).unwrap().with_timezone(&Utc)
}

/// A router that reads the latest words: questions inspect, everything else changes, and
/// Stage 0 calls words like "it", "that" and "too" a change to the open item. Calls are counted.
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

/// One open pill thread on a scripted clock, with a rules file and an Applications folder in a
/// temporary folder under `config_root`.
pub struct Thread {
    pub ctx: TurnContext,
    pub router: KeywordRouter,
    pub clock: Arc<ScriptedClock>,
    pub said: Arc<Mutex<Vec<String>>>,
    pub rules: PathBuf,
    pub apps_dir: PathBuf,
    _dir: Option<Arc<tempfile::TempDir>>,
}

impl Thread {
    /// A thread with no rules file yet.
    pub fn open() -> Thread {
        let dir = Arc::new(tempfile::tempdir_in(config_root()).unwrap());
        let rules = dir.path().join("rules.json");
        let apps_dir = dir.path().join("Applications");
        std::fs::create_dir_all(&apps_dir).unwrap();
        Thread::on(rules, apps_dir, Some(dir))
    }

    /// A thread with these rules saved.
    pub fn with(rules: Vec<TechnologyManagementRule>) -> Thread {
        let thread = Thread::open();
        save_rules(&thread.rules, rules);
        thread
    }

    /// A second thread on the same rules file and Applications folder.
    pub fn sharing(other: &Thread) -> Thread {
        Thread::on(other.rules.clone(), other.apps_dir.clone(), other._dir.clone())
    }

    fn on(rules: PathBuf, apps_dir: PathBuf, dir: Option<Arc<tempfile::TempDir>>) -> Thread {
        let clock = Arc::new(ScriptedClock::new(start_now()));
        let mut ctx = TurnContext::default();
        ctx.clock = clock.clone();
        let mut thread = Thread { ctx, router: KeywordRouter::default(), clock, said: Arc::default(), rules, apps_dir, _dir: dir };
        thread.refresh_apps(&[]);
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

    pub fn say(&mut self, text: &str) -> String {
        let reply = self.turn(text).speech.unwrap_or_default();
        assert_plain(&reply);
        reply
    }

    pub fn saved(&self) -> Vec<TechnologyManagementRule> {
        saved(&self.rules)
    }

    pub fn calls(&self) -> usize {
        self.router.calls.load(Ordering::SeqCst)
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

/// `rule` on a one time schedule from `from` to `to` seconds after `START`.
pub fn timed(mut rule: TechnologyManagementRule, from: i64, to: i64) -> TechnologyManagementRule {
    rule.schedule.time_based = TimeBasedSchedule::OneTimeSchedule { start_at: at(from), end_at: at(to) };
    rule
}

pub fn youtube(seal: Seal) -> TechnologyManagementRule {
    site_rule("yt", "Block YouTube", &["youtube.com"], seal)
}

/// The seconds from `START` to the end of the saved rule's one time schedule.
pub fn ends_after(rule: &TechnologyManagementRule) -> i64 {
    let TimeBasedSchedule::OneTimeSchedule { end_at, .. } = &rule.schedule.time_based else {
        panic!("not a one time schedule: {:?}", rule.schedule)
    };
    (time(end_at) - start_now().moment.utc).num_seconds()
}

pub fn sites_of(rule: &TechnologyManagementRule) -> Vec<String> {
    match &rule.target {
        Target::SpecificWebsites { sites } => sites.clone(),
        other => panic!("not a website rule: {other:?}"),
    }
}

/// A Maeve reply: at most two sentences and no em or en dash.
pub fn assert_plain(reply: &str) {
    let chars: Vec<char> = reply.chars().collect();
    let sentences = chars
        .iter()
        .enumerate()
        .filter(|(i, c)| matches!(c, '.' | '?' | '!') && chars.get(i + 1).is_none_or(|next| next.is_whitespace()))
        .count();
    assert!(sentences <= 2, "{sentences} sentences: {reply}");
    // AC-013: the rule list puts one em dash between a rule's name and what it blocks.
    let rest = reply.replace(" \u{2014} blocks ", " blocks ");
    assert!(!rest.contains('\u{2014}') && !rest.contains('\u{2013}'), "dash in: {reply}");
}
