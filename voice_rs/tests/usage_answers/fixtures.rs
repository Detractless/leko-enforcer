//! The thread, day file and limit rule fixtures of the usage answer tests. The router counts its
//! calls, so a test can prove an answer used no Teacher.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use leko_core::domain::ProofNow;
use leko_core::models::{Pass, Penalty, Period, Schedule, Seal, Sharing, Target, UsageLimit};
use leko_core::services::usage_days::{days_dir, AppDay, DayFile, SiteDay};
use leko_core::services::{budget_period_key, usage_state_path};
use leko_core::store::native_json::NativeStore;
use leko_core::{Moment, TechnologyManagementRule};
use leko_glide::scoring::Scorer;
use leko_glide::{ChoiceRequest, ChoiceResult, DecisionError, NoulRequest, NoulResult};
use leko_voice::dialog::actions::turn_clock::ScriptedClock;
use leko_voice::replies::{handle_voice_turn_with_paths, VoiceTurnResult};
use leko_voice::turn_context::TurnContext;
use leko_voice::workers::{SttBackend, TtsBackend};

/// A Thursday: the week is 2026-12-07 to 2026-12-10.
pub const START: &str = "2026-12-10T14:42:00Z";

fn config_root() -> &'static Path {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| {
        let root = std::env::temp_dir().join(format!("leko-usage-answers-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        std::env::set_var("LEKO_PILL_CONFIG_DIR", &root);
        root
    })
}

pub fn start_now() -> ProofNow {
    ProofNow { moment: Moment::parse(START, "UTC".parse().unwrap()).unwrap(), uptime_ms: 3_600_000, boot: "test-boot".into() }
}

/// A router that only counts how often the Teacher path asks it.
#[derive(Default)]
pub struct CountingRouter {
    pub calls: AtomicUsize,
}

impl Scorer for CountingRouter {
    fn score_choice(&self, req: &ChoiceRequest) -> Result<ChoiceResult, DecisionError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let mut probabilities = BTreeMap::new();
        for (key, _) in &req.options {
            probabilities.insert(key.clone(), 1.0 / req.options.len() as f64);
        }
        Ok(ChoiceResult { predicted: req.options[0].0.clone(), probabilities, margin: 0.0, latency_ms: 0.0 })
    }

    fn score_noul(&self, _req: &NoulRequest) -> Result<NoulResult, DecisionError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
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

/// One open pill thread on a scripted clock, with a rules file path in a temporary folder.
pub struct Thread {
    pub ctx: TurnContext,
    pub router: CountingRouter,
    pub said: Arc<Mutex<Vec<String>>>,
    pub rules: PathBuf,
    _dir: tempfile::TempDir,
}

impl Thread {
    pub fn open() -> Thread {
        let dir = tempfile::tempdir_in(config_root()).unwrap();
        let rules = dir.path().join("rules.json");
        let mut ctx = TurnContext::default();
        ctx.clock = Arc::new(ScriptedClock::new(start_now()));
        Thread { ctx, router: CountingRouter::default(), said: Arc::default(), rules, _dir: dir }
    }

    /// A thread with these rules saved.
    pub fn with(rules: Vec<TechnologyManagementRule>) -> Thread {
        let thread = Thread::open();
        leko_core::store::atomic::save(&thread.rules, &NativeStore { version: 1, rules }).unwrap();
        thread
    }

    pub fn turn(&mut self, text: &str) -> VoiceTurnResult {
        let tts = Said(Arc::clone(&self.said));
        let none = Path::new("");
        handle_voice_turn_with_paths(&self.router, &NoStt, &tts, &mut self.ctx, &[], text, &self.rules, none, none).unwrap()
    }

    pub fn say(&mut self, text: &str) -> String {
        self.turn(text).speech.unwrap_or_default()
    }

    /// Runs one footer pick on the usage card; None when it is ignored.
    pub fn pick(&mut self, id: &str) -> Option<VoiceTurnResult> {
        let raw = format!(r#"{{"action":"footer_pick","node":"usage_card","id":"{id}"}}"#);
        let line = leko_voice::conversation::footer::line::parse(&raw)?;
        let tts = Said(Arc::clone(&self.said));
        let none = Path::new("");
        leko_voice::conversation::footer::turn::run_line(&self.router, &tts, &mut self.ctx, &line, &self.rules, none, none, None).unwrap()
    }

    pub fn payload(&self) -> Option<serde_json::Value> {
        self.ctx.dialog.frame.payload.clone()
    }

    pub fn labels(&self) -> Vec<String> {
        let footer = leko_voice::conversation::footer_of(&self.ctx);
        footer["options"].as_array().map(|list| list.iter().filter_map(|o| o["label"].as_str().map(str::to_string)).collect()).unwrap_or_default()
    }

    pub fn teacher_calls(&self) -> usize {
        self.router.calls.load(Ordering::SeqCst)
    }

    /// Writes the day file of `date` ("2026-12-10") with these apps and sites.
    pub fn day(&self, date: &str, apps: &[(&str, &str, u64, u32)], sites: &[(&str, u64, u32)]) {
        let file = DayFile {
            apps: apps.iter().map(|(id, name, seconds, opens)| (id.to_string(), AppDay { name: name.to_string(), seconds: *seconds, opens: *opens })).collect(),
            sites: sites.iter().map(|(domain, seconds, opens)| (domain.to_string(), SiteDay { seconds: *seconds, opens: *opens })).collect(),
        };
        let dir = days_dir(&self.rules);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(format!("{date}.json")), serde_json::to_vec(&file).unwrap()).unwrap();
    }

    /// Writes a day file that cannot be read.
    pub fn broken_day(&self, date: &str) {
        let dir = days_dir(&self.rules);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(format!("{date}.json")), b"{ not json").unwrap();
    }

    /// Saves the usage counters: (rule id, used seconds, sessions) for each rule in the file.
    pub fn counters(&self, rules: &[TechnologyManagementRule], used: &[(&str, u64, u32)]) {
        let moment = start_now().moment;
        let mut state = serde_json::json!({"version": 1, "rules": {}});
        for (id, seconds, sessions) in used {
            // A site counter of a separate rule is keyed `rule_id::site`.
            let rule = rules.iter().find(|rule| rule.id == id.split("::").next().unwrap()).unwrap();
            state["rules"][*id] = serde_json::json!({"rule_id": id, "period_key": budget_period_key(rule, &moment), "active_seconds": seconds, "sessions": sessions});
        }
        std::fs::write(usage_state_path(&self.rules), serde_json::to_vec(&state).unwrap()).unwrap();
    }
}

fn base_rule(id: &str, name: &str, usage_based: Option<UsageLimit>) -> TechnologyManagementRule {
    TechnologyManagementRule {
        id: id.into(),
        name: name.into(),
        enabled: true,
        target: Target::SpecificWebsites { sites: vec!["social.example".to_string()] },
        schedule: Schedule { usage_based, ..Schedule::default() },
        penalty: Some(Penalty::ForceClosePenalty),
        pass: Pass::NoPass,
        seal: Seal::NoSeal,
        created_at: START.into(),
        updated_at: START.into(),
    }
}

/// A Time Limit rule: `minutes` a day.
pub fn time_limit(id: &str, name: &str, minutes: u32) -> TechnologyManagementRule {
    base_rule(id, name, Some(UsageLimit::TimeLimit { minutes, period: Period::Daily, sharing: Default::default() }))
}

/// A Time Limit rule whose `sites` each get their own `minutes` a day.
pub fn separate_limit(id: &str, name: &str, minutes: u32, sites: &[&str]) -> TechnologyManagementRule {
    let mut rule = base_rule(id, name, Some(UsageLimit::TimeLimit { minutes, period: Period::Daily, sharing: Sharing::Separate }));
    rule.target = Target::SpecificWebsites { sites: sites.iter().map(|site| site.to_string()).collect() };
    rule
}

/// A Session Limit rule: `opens` a week.
pub fn session_limit(id: &str, name: &str, opens: u32) -> TechnologyManagementRule {
    base_rule(id, name, Some(UsageLimit::SessionLimit { max_sessions: opens, period: Period::Weekly }))
}

/// A plain always-on block rule with no limit.
pub fn plain_rule(id: &str, name: &str) -> TechnologyManagementRule {
    base_rule(id, name, None)
}

/// The days the answer tests share: today, yesterday and Monday of the same week.
pub fn week_of_use(t: &Thread) {
    t.day(
        "2026-12-10",
        &[("com.vivaldi", "Vivaldi", 14400, 3), ("com.slack", "Slack", 1800, 4), ("com.xcode", "Xcode", 600, 1)],
        &[("youtube.com", 4320, 6)],
    );
    t.day("2026-12-09", &[("com.vivaldi", "Vivaldi", 7200, 2), ("com.notes", "Notes", 60, 1)], &[("youtube.com", 1800, 2)]);
    t.day("2026-12-07", &[("com.xcode", "Xcode", 14400, 1)], &[]);
}
