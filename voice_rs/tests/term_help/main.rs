//! term-help-and-pill-tooltips: Maeve explains the Leko ladder words, says what she can do, offers
//! practical focus help and answers a craving calmly, all from the real setup. Every thread runs
//! on a scripted clock with its rules file in a temporary config folder.

mod focus_and_urge;
mod replies_and_layout;
mod term_menu;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use chrono::Duration;
use leko_core::domain::ProofNow;
use leko_core::models::{Pass, PassCap, PassLength, PassRequirement, Penalty, Schedule, Seal, Target, TimeBasedSchedule};
use leko_core::store::native_json::NativeStore;
use leko_core::{Moment, TechnologyManagementRule};
use leko_glide::scoring::Scorer;
use leko_glide::{ChoiceRequest, ChoiceResult, DecisionError, NoulRequest, NoulResult};
use leko_voice::dialog::actions::turn_clock::ScriptedClock;
use leko_voice::dialog::setup::running_apps::FixedRunning;
use leko_voice::dialog::setup::AppCatalog;
use leko_voice::dialog::term_help::terms;
use leko_voice::dialog::spec;
use leko_voice::replies::handle_voice_turn_with_paths;
use leko_voice::turn_context::TurnContext;
use leko_voice::workers::{SttBackend, TtsBackend};

pub const START: &str = "2026-12-10T14:42:00Z";
pub const COUNTDOWN: Seal = Seal::CountdownSeal { wait_seconds: 600, unseal_requested_at: None };

pub fn config_root() -> &'static Path {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| {
        let root = std::env::temp_dir().join(format!("leko-term-help-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        std::env::set_var("LEKO_PILL_CONFIG_DIR", &root);
        root
    })
}

pub fn start_now() -> ProofNow {
    ProofNow { moment: Moment::parse(START, "UTC".parse().unwrap()).unwrap(), uptime_ms: 3_600_000, boot: "test-boot".into() }
}

pub fn at(secs: i64) -> String {
    (start_now().moment.utc + Duration::seconds(secs)).to_rfc3339()
}

/// A router that reads the latest words: questions inspect and everything else changes.
#[derive(Default)]
pub struct KeywordRouter;

impl Scorer for KeywordRouter {
    fn score_choice(&self, req: &ChoiceRequest) -> Result<ChoiceResult, DecisionError> {
        let text = req.state.rsplit("Latest words: ").next().unwrap_or(&req.state).to_lowercase();
        let first = text.split(|c: char| !c.is_alphanumeric()).find(|w| !w.is_empty()).unwrap_or("");
        let has = |key: &str| req.options.iter().any(|(k, _)| k == key);
        let pick = if has("new_topic") {
            "new_topic"
        } else if has("in_scope_blocker_or_habits") {
            "in_scope_blocker_or_habits"
        } else if has("change_state") && has("inspect_state") {
            if ["is", "what", "which", "do", "does", "are", "how", "can"].contains(&first) { "inspect_state" } else { "change_state" }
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

/// One open pill thread on a scripted clock with a rules file in a temporary folder.
pub struct Thread {
    pub ctx: TurnContext,
    pub clock: Arc<ScriptedClock>,
    pub said: Arc<Mutex<Vec<String>>>,
    pub rules: PathBuf,
    _dir: tempfile::TempDir,
}

impl Thread {
    pub fn open() -> Thread {
        let dir = tempfile::tempdir_in(config_root()).unwrap();
        let rules = dir.path().join("rules.json");
        let apps_dir = dir.path().join("Applications");
        std::fs::create_dir_all(&apps_dir).unwrap();
        let mut ctx = TurnContext::default();
        let clock = Arc::new(ScriptedClock::new(start_now()));
        ctx.clock = clock.clone();
        ctx.apps = AppCatalog::new(vec![apps_dir], Arc::new(FixedRunning(Vec::new())));
        ctx.apps.refresh();
        Thread { ctx, clock, said: Arc::default(), rules, _dir: dir }
    }

    pub fn with(rules: Vec<TechnologyManagementRule>) -> Thread {
        let thread = Thread::open();
        leko_core::store::atomic::save(&thread.rules, &NativeStore { version: 1, rules }).unwrap();
        thread
    }

    pub fn say(&mut self, text: &str) -> String {
        let tts = Said(Arc::clone(&self.said));
        let none = Path::new("");
        let out = handle_voice_turn_with_paths(&KeywordRouter, &NoStt, &tts, &mut self.ctx, &[], text, &self.rules, none, none).unwrap();
        let reply = out.speech.unwrap_or_default();
        assert_plain(&reply);
        reply
    }

    pub fn saved(&self) -> Vec<TechnologyManagementRule> {
        if !self.rules.exists() {
            return Vec::new();
        }
        leko_core::store::atomic::load(&self.rules).unwrap().rules
    }
}

/// An always on, enabled rule called `name`.
pub fn rule(id: &str, name: &str, target: Target) -> TechnologyManagementRule {
    TechnologyManagementRule {
        id: id.into(),
        name: name.into(),
        enabled: true,
        target,
        schedule: Schedule::default(),
        penalty: Some(Penalty::ForceClosePenalty),
        pass: Pass::NoPass,
        seal: Seal::NoSeal,
        created_at: START.into(),
        updated_at: START.into(),
    }
}

pub fn sites(id: &str, name: &str, list: &[&str]) -> TechnologyManagementRule {
    rule(id, name, Target::SpecificWebsites { sites: list.iter().map(|s| s.to_string()).collect() })
}

/// The YouTube rule for the next hour, sealed with a countdown and with an earned pass.
pub fn youtube_hour() -> TechnologyManagementRule {
    let mut yt = sites("yt", "Block YouTube", &["youtube.com"]);
    yt.schedule.time_based = TimeBasedSchedule::OneTimeSchedule { start_at: at(0), end_at: at(3600) };
    yt.seal = COUNTDOWN;
    yt.pass = Pass::EarnPass {
        requirement: PassRequirement::MentalPass,
        length: PassLength::TimedPass { minutes: 5 },
        cap: PassCap::LimitedPasses { max_per_window: 3 },
    };
    yt
}

pub fn social_pack() -> TechnologyManagementRule {
    let target = Target::TopicDetectedWebsites { topics: Vec::new(), policy_packs: vec!["social_media".into()] };
    rule("pack-social_media", "Social media", target)
}

pub fn gossip() -> TechnologyManagementRule {
    rule("gossip", "No gossip", Target::CustomWebsiteRule { text: "celebrity gossip".into(), yes_description: None, no_description: None })
}

pub fn reddit_pomodoro() -> TechnologyManagementRule {
    let mut rd = sites("rd", "Block Reddit", &["reddit.com"]);
    rd.schedule.time_based = TimeBasedSchedule::PomodoroSchedule { work_minutes: 25, break_minutes: 5, cycles: 4, started_at: None };
    rd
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
    assert!(!reply.contains('\u{2014}') && !reply.contains('\u{2013}'), "dash in: {reply}");
}

/// AC-020: "each ladder term is explained and a real example is added"
#[test]
fn each_ladder_term_is_explained_and_a_real_example_is_added() {
    // No setup: the definition alone, for the singular and the plural.
    for term in terms::all() {
        for form in &term.forms {
            let mut empty = Thread::open();
            assert_eq!(empty.say(&format!("What does {form} mean?")), term.spoken, "{form}");
        }
    }
    let spoken = |id: &str| terms::by_id(id).unwrap().spoken.clone();
    let mut other = Thread::open();
    assert_eq!(other.say("What is a seal?"), spoken("seal"));
    assert_eq!(other.say("Explain Pomodoro"), spoken("pomodoro_schedule"));
    let pack = other.say("What are policy packs?");
    assert_eq!(pack, spoken("topic_detected_websites"));
    assert!(pack.contains("Topic-Detected Websites"), "{pack}");
    assert_eq!(other.say("What is a custom rule?"), spoken("custom_website_rule"));
    assert_eq!(other.say("What does penalty mean?"), spoken("penalty"));
    // The list Maeve reads out is built from the term file, not kept by hand.
    assert_eq!(spec::say("terms.term_list", &[]), terms::term_list());
    assert_eq!(terms::all().len(), 24);

    // A real setup: one short second sentence names a real rule.
    let mut setup = Thread::with(vec![youtube_hour(), social_pack(), gossip(), reddit_pomodoro()]);
    for (id, example) in [
        ("target", "Your YouTube rule's target is youtube.com."),
        ("schedule", "Your YouTube rule's schedule ends at 3:42 PM."),
        ("seal", "Your YouTube rule has a countdown seal."),
        ("pass", "Your YouTube rule lets you earn a pass."),
        ("earn_pass", "Your YouTube rule lets you earn a pass."),
        ("topic_detected_websites", "Your social media Topic-Detected Websites rule is on."),
        ("custom_website_rule", "Your No gossip Custom Website Rule blocks anything about celebrity gossip."),
        ("pomodoro_schedule", "Your Reddit rule runs on a Pomodoro schedule."),
        ("penalty", "Your YouTube rule uses this."),
        ("force_close_penalty", "Your YouTube rule uses this."),
        ("time_based", "Your YouTube rule uses this."),
        ("specific_websites", "Your YouTube rule uses this."),
        ("one_time_schedule", "Your YouTube rule uses this."),
        ("always_on_schedule", "Your Social media rule uses this."),
        ("countdown_seal", "Your YouTube rule uses this."),
    ] {
        let form = &terms::by_id(id).unwrap().forms[0];
        assert_eq!(setup.say(&format!("What does {form} mean?")), format!("{} {example}", spoken(id)), "{id}");
    }
    // No rule uses these, so the definition stands alone.
    for id in ["whole_device", "usage_based", "time_limit", "session_limit", "routine_schedule", "allow_only_apps"] {
        let form = &terms::by_id(id).unwrap().forms[0];
        assert_eq!(setup.say(&format!("What does {form} mean?")), spoken(id), "{id}");
    }
    assert_eq!(setup.saved().len(), 4, "explaining changes nothing");
    println!("each ladder term is explained and a real example is added: ok");
}

/// AC-003: "an unknown word is not explained with a made up meaning"
#[test]
fn an_unknown_word_is_not_explained_with_a_made_up_meaning() {
    let mut thread = Thread::with(vec![youtube_hour()]);
    for (text, word) in [("What does flux mean?", "Flux"), ("What is the meaning of glimmer?", "Glimmer"), ("Define streak mode", "Streak mode")] {
        assert_eq!(thread.say(text), format!("{word} is not a Leko word. I can explain {}.", terms::term_list()), "{text}");
    }
    assert!(terms::all().iter().all(|t| !t.forms.iter().any(|f| f.eq_ignore_ascii_case("flux"))));
    assert_eq!(thread.saved(), vec![youtube_hour()], "nothing changed");
    println!("an unknown word is not explained with a made up meaning: ok");
}

/// AC-004: "the capability reply names real actions and a real rule"
#[test]
fn the_capability_reply_names_real_actions_and_a_real_rule() {
    let actions = spec::say("general.capability_actions", &[]);
    for action in ["block a site", "an app", "a policy pack", "for a set time", "seal a block", "check or list your rules"] {
        assert!(actions.contains(action), "{action}");
    }
    let capability = spec::say("general.capability", &[]);
    let mut empty = Thread::open();
    assert_eq!(empty.say("What can you do?"), capability);
    assert!(capability.starts_with(&actions));

    let mut with_site = Thread::with(vec![youtube_hour()]);
    assert_eq!(
        with_site.say("What can you do?"),
        format!("{actions} Your Block YouTube rule is on, so try asking me if YouTube is blocked.")
    );
    let mut with_pack = Thread::with(vec![social_pack()]);
    assert_eq!(with_pack.say("How can you help?"), format!("{actions} For example, ask me to list your rules, such as Social media."));
    println!("the capability reply names real actions and a real rule: ok");
}

/// "rule is a term with a spoken definition"
#[test]
fn rule_is_a_term_with_a_spoken_definition() {
    term_menu::check_rule_term();
    println!("rule is a term with a spoken definition: ok");
}

/// "the terms question has six options and each gives its definition"
#[test]
fn the_terms_question_has_six_options_and_each_gives_its_definition() {
    term_menu::check_terms_question();
    println!("the terms question has six options and each gives its definition: ok");
}

/// AC-007: "help replies are short plain and dash free"
#[test]
fn help_replies_are_short_plain_and_dash_free() {
    replies_and_layout::check_help_replies();
    println!("help replies are short plain and dash free: ok");
}

/// AC-017: "the spoken definition matches the tooltip source"
#[test]
fn the_spoken_definition_matches_the_tooltip_source() {
    replies_and_layout::check_tooltip_source();
    println!("the spoken definition matches the tooltip source: ok");
}

/// AC-019: "the layout rules hold and protected paths are untouched"
#[test]
fn the_layout_rules_hold_and_protected_paths_are_untouched() {
    replies_and_layout::check_layout_and_paths();
    println!("the layout rules hold and protected paths are untouched: ok");
}
