//! AC-006, AC-007, AC-008, AC-011 and AC-012: the live rules file, which rules count, one
//! batch call per page, safe reads, and the new rule kind in core's store and the app enforcer.

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

use chrono::{Duration as Span, SecondsFormat, Utc};
use leko_cli::arguments::parse;
use leko_cli::services::enforcement_loop::enforce_with;
use leko_cli::services::os_executor::{MockExecutor, ObservedApp};
use leko_cli::browser_guard::running_browsers::{AppSystem, RunningApp};
use leko_core::models::{Pass, PassCap, PassLength, PassRequirement, Penalty, Schedule, Seal, Target, TimeBasedSchedule};
use leko_core::services::{pass_state_path, save_pass_state, PassStateFile, StoredPass};
use leko_core::store::{load, save, NativeStore};
use leko_core::TechnologyManagementRule;
use leko_daemon::evaluate::DaemonService;
use serde_json::{json, Value};

use super::mock_glide::{body_text, page, request, MockGlide, BLOCK_WEBSITE};

fn rule(id: &str, target: Target) -> TechnologyManagementRule {
    TechnologyManagementRule {
        id: id.to_string(),
        name: format!("Rule {id}"),
        enabled: true,
        target,
        schedule: Schedule::default(),
        penalty: Some(Penalty::ForceClosePenalty),
        pass: Pass::default(),
        seal: Seal::default(),
        created_at: "2026-01-01T00:00:00Z".to_string(),
        updated_at: "2026-01-01T00:00:00Z".to_string(),
    }
}

fn custom(id: &str, text: &str) -> TechnologyManagementRule {
    rule(id, Target::CustomWebsiteRule { text: text.to_string(), yes_description: None, no_description: None })
}

fn write_rules(path: &Path, rules: Vec<TechnologyManagementRule>) {
    save(path, &NativeStore { version: 1, rules }).unwrap();
}

fn stamp(span: Span) -> String {
    (Utc::now() + span).to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn set_mtime(path: &Path, at: SystemTime) {
    fs::File::options().write(true).open(path).unwrap().set_modified(at).unwrap();
}

fn active_texts(service: &DaemonService) -> Vec<String> {
    service.rules_file.active_rules(Utc::now()).into_iter().map(|r| r.text).collect()
}

fn mtime(path: &Path) -> SystemTime {
    fs::metadata(path).unwrap().modified().unwrap()
}

/// The rule texts of the last custom_rules batch call.
fn last_batch(mock: &MockGlide) -> Vec<Value> {
    let batches = mock.calls_in_mode("custom_rules");
    batches.last().expect("a custom_rules call")["rules"].as_array().unwrap().clone()
}

fn texts(rows: &[Value]) -> Vec<String> {
    rows.iter().map(|r| r["rule"].as_str().unwrap().to_string()).collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rules_file_edit_is_picked_up_on_next_request_without_restart() {
    let mock = MockGlide::new();
    let path = mock.dir.path().join("rules.json");
    let service = mock.service(Some(&path));
    let shop = page("https://shop.test/item", "Item", &body_text("item", 40));

    write_rules(&path, vec![custom("c1", "Block shopping pages.")]);
    service.evaluate_page(page("https://shop.test/item", "Item", &body_text("item", 40))).await;
    assert_eq!(texts(&last_batch(&mock)), ["Block shopping pages."]);

    let first = mtime(&path);
    write_rules(&path, vec![custom("c1", "Block video pages.")]);
    set_mtime(&path, first);
    service.evaluate_page(shop).await;
    assert_eq!(texts(&last_batch(&mock)), ["Block video pages."], "a size change with the same mtime was missed");

    let size = fs::metadata(&path).unwrap().len();
    write_rules(&path, vec![custom("c1", "Block audio pages.")]);
    assert_eq!(fs::metadata(&path).unwrap().len(), size, "the test edit must keep the size");
    set_mtime(&path, first + Duration::from_secs(2));
    service.evaluate_page(page("https://shop.test/item", "Item", &body_text("item", 40))).await;
    assert_eq!(texts(&last_batch(&mock)), ["Block audio pages."], "an mtime change with the same size was missed");
    assert_eq!(mock.calls_in_mode("custom_rules").len(), 3);
    assert_eq!(service.rules_file.warnings(), 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_active_file_rules_merge_after_caller_rules() {
    let mock = MockGlide::new();
    let path = mock.dir.path().join("rules.json");
    let service = mock.service(Some(&path));
    let mut disabled = custom("c2", "Rule disabled");
    disabled.enabled = false;
    let mut past = custom("c3", "Rule out of schedule");
    past.schedule.time_based = TimeBasedSchedule::OneTimeSchedule { start_at: stamp(Span::days(-3)), end_at: stamp(Span::days(-2)) };
    let mut window = custom("c4", "Rule in its one time window");
    window.schedule.time_based = TimeBasedSchedule::OneTimeSchedule { start_at: stamp(Span::hours(-1)), end_at: stamp(Span::hours(1)) };
    let mut passed = custom("c5", "Rule with a pass");
    passed.pass = Pass::EarnPass {
        requirement: PassRequirement::PhysicalPass,
        length: PassLength::TimedPass { minutes: 30 },
        cap: PassCap::UnlimitedPasses,
    };
    let described = rule(
        "c8",
        Target::CustomWebsiteRule {
            text: "Rule with descriptions".to_string(),
            yes_description: Some("Yes, the page sells things".to_string()),
            no_description: Some("No, the page sells nothing".to_string()),
        },
    );
    let apps = rule("a1", Target::SpecificApps { apps: vec!["com.example.Game".to_string()] });
    let file_rules = vec![
        custom("c1", "Rule file active"),
        disabled,
        past,
        window,
        passed,
        custom("c6", "   "),
        custom("c7", "Block shopping pages."),
        apps,
        described,
    ];
    write_rules(&path, file_rules);

    let with_pass_off = ["Rule file active", "Rule in its one time window", "Rule with a pass", "   ", "Block shopping pages.", "Rule with descriptions"];
    assert_eq!(active_texts(&service), with_pass_off);

    let earned = stamp(Span::minutes(-1));
    let passes = PassStateFile {
        version: 1,
        passes: HashMap::from([(
            "c5".to_string(),
            StoredPass {
                rule_id: "c5".to_string(),
                requirement: "PhysicalPass".to_string(),
                earned_at: earned.clone(),
                window_key: earned[..10].to_string(),
                used_in_window: 1,
            },
        )]),
    };
    save_pass_state(&pass_state_path(&path), &passes).unwrap();
    let with_pass_on = ["Rule file active", "Rule in its one time window", "   ", "Block shopping pages.", "Rule with descriptions"];
    assert_eq!(active_texts(&service), with_pass_on, "a rule with an active pass must not count");

    let req = request(json!({
        "url": "https://shop.test/cart", "title": "Cart", "text": body_text("cart", 30),
        "custom_rules": ["Block shopping pages.", "  ", " Rule from caller "], "custom_rule_threshold": 0.4,
    }));
    service.evaluate_page(req).await;
    let rows = last_batch(&mock);
    let want = ["Block shopping pages.", "Rule from caller", "Rule file active", "Rule in its one time window", "Rule with descriptions"];
    assert_eq!(texts(&rows), want, "caller rules first, blank skipped, duplicate text once");
    assert_eq!(rows[0]["threshold"], 0.4);
    assert_eq!(rows[1]["threshold"], 0.4);
    assert!(rows[2].get("threshold").is_none(), "file rules use the glide default threshold");
    assert!(rows[0].get("yes_description").is_none(), "the caller copy of a duplicate wins");
    assert_eq!(rows[4]["yes_description"], "Yes, the page sells things");
    assert_eq!(rows[4]["no_description"], "No, the page sells nothing");
    assert_eq!(mock.calls_in_mode("custom_rules").len(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn r_custom_rules_cost_one_batch_call_and_none_after_block() {
    let mock = MockGlide::new();
    let path = mock.dir.path().join("rules.json");
    let service = mock.service(Some(&path));
    write_rules(&path, vec![custom("c1", "First rule"), custom("c2", "Second rule"), custom("c3", "Third rule")]);

    for (at, name) in [(1usize, "Second rule"), (0, "First rule"), (2, "Third rule")] {
        mock.clear_calls();
        mock.answer_rules(&format!(r#"{{"verdict":"BLOCK","blocked_index":{at},"scores":[0.9,0.9,0.9],"thresholds":[0.7,0.7,0.7]}}"#));
        let prefix = name.replace(' ', "").to_lowercase();
        let record = service.evaluate_page(page("https://rules.test/a", "A", &body_text(&prefix, 30))).await;
        assert_eq!(record.verdict, "BLOCK");
        assert_eq!(record.policy_triggered.as_deref(), Some(format!("custom_rule:{name}").as_str()));
        assert!(mock.calls_in_mode("website").is_empty(), "the website check runs only for the nsfw and streaming packs");
        assert_eq!(mock.calls_in_mode("custom_rules").len(), 1, "R rules must cost one batch call");
        assert_eq!(texts(&last_batch(&mock)), ["First rule", "Second rule", "Third rule"]);
    }

    mock.clear_calls();
    let nsfw = leko_core::domain::pack_rule("nsfw", "adult content", "2026-01-01T00:00:00Z");
    write_rules(&path, vec![nsfw, custom("c1", "First rule"), custom("c2", "Second rule"), custom("c3", "Third rule")]);
    mock.answer_website(BLOCK_WEBSITE);
    let record = service.evaluate_page(page("https://rules.test/b", "B", &body_text("blocked", 30))).await;
    assert_eq!((record.verdict.as_str(), record.policy_triggered.as_deref()), ("BLOCK", Some("nsfw")));
    assert_eq!(mock.calls().len(), 1, "no rule may be scored after a website BLOCK");

    let bare = MockGlide::new();
    let no_rules = bare.service(None);
    no_rules.evaluate_page(page("https://rules.test/c", "C", &body_text("plain", 30))).await;
    assert!(bare.calls().is_empty(), "zero rules means no glide call at all");
}

fn dir_names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn missing_corrupt_and_old_rules_files_are_safe_and_never_written() {
    let mock = MockGlide::new();
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("rules.json");
    let service = mock.service(Some(&path));
    let now = Utc::now;

    assert!(service.rules_file.active_rules(now()).is_empty());
    service.evaluate_page(page("https://safe.test/a", "A", &body_text("missing", 30))).await;
    assert!(!path.exists(), "the daemon must never create the rules file");
    assert_eq!(service.rules_file.warnings(), 0);

    write_rules(&path, vec![custom("c1", "Keep me")]);
    let good = fs::read(&path).unwrap();
    assert_eq!(service.rules_file.active_rules(now()).len(), 1);

    let bad_versions: [&[u8]; 3] = [b"{ not json", b"", &good[..good.len() / 2]];
    for (n, bytes) in bad_versions.iter().enumerate() {
        fs::write(&path, bytes).unwrap();
        let kept: Vec<String> = service.rules_file.active_rules(now()).into_iter().map(|r| r.text).collect();
        assert_eq!(kept, ["Keep me"], "bad version {n} dropped the last good rules");
        assert_eq!(service.rules_file.active_rules(now()).len(), 1);
        assert_eq!(service.rules_file.warnings(), n as u64 + 1, "one log line per bad version");
        let record = service.evaluate_page(page("https://safe.test/b", "B", &body_text(&format!("bad{n}x"), 30))).await;
        assert_eq!(record.verdict, "ALLOW");
        assert_eq!(fs::read(&path).unwrap(), *bytes, "the daemon rewrote a bad file");
    }

    let old_store = NativeStore { version: 1, rules: vec![rule("a1", Target::SpecificApps { apps: vec!["notes".to_string()] })] };
    save(&path, &old_store).unwrap();
    let before = (fs::read(&path).unwrap(), mtime(&path), dir_names(folder.path()));
    assert!(service.rules_file.active_rules(now()).is_empty());
    assert_eq!(service.rules_file.loaded_rule_count(), 1, "an old file must load unchanged");
    mock.clear_calls();
    service.evaluate_page(page("https://safe.test/c", "C", &body_text("old", 30))).await;
    assert!(mock.calls_in_mode("custom_rules").is_empty());
    assert_eq!(load(&path).unwrap(), old_store);
    assert_eq!((fs::read(&path).unwrap(), mtime(&path), dir_names(folder.path())), before, "the rules file was written");
    assert_eq!(service.rules_file.warnings(), 3);

    fs::remove_file(&path).unwrap();
    assert!(service.rules_file.active_rules(now()).is_empty(), "a removed file means no rules");
}

/// A fake OS for the browser guard: one old browser with no heartbeat, which must never be closed
/// on the first tick.
#[derive(Debug)]
struct SilentBrowser;

impl AppSystem for SilentBrowser {
    fn running(&self) -> Result<Vec<RunningApp>, String> {
        Ok(vec![RunningApp { pid: 30, bundle: Some("com.vivaldi.Vivaldi".to_string()), executable: None, launched_ms: Some(1) }])
    }
    fn ask_to_quit(&mut self, _: i32, _: &str) -> Result<(), String> { panic!("closed a browser on the first tick") }
    fn force_quit(&mut self, _: i32, _: &str) -> Result<(), String> { panic!("closed a browser on the first tick") }
}

/// Run the enforcer once; returns the mock and the guard status text it wrote.
fn run_enforcer(label: &str, rules: Vec<TechnologyManagementRule>) -> (MockExecutor, String) {
    let dir = tempfile::tempdir().unwrap();
    let store = dir.path().join(format!("{label}.json"));
    write_rules(&store, rules);
    let (beats, events) = (dir.path().join("browser-heartbeats"), dir.path().join("browser-guard-events.json"));
    let argv: Vec<String> = [
        "enforce", store.to_str().unwrap(), "--once", "--at", "2026-01-01T12:00:00Z",
        "--heartbeats", beats.to_str().unwrap(), "--guard-events", events.to_str().unwrap(),
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let parsed = parse(&argv).unwrap();
    let mut mock = MockExecutor { guard_system: Some(Box::new(SilentBrowser)), ..Default::default() };
    mock.apps.push(ObservedApp { pid: 20, bundle: Some("com.example.Shop".to_string()) });
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let result = enforce_with(&parsed, &mut out, &mut err, &mut mock);
    assert!(result.is_ok(), "{label}: {}", String::from_utf8_lossy(&err));
    let status = fs::read_to_string(dir.path().join("browser-guard-status.json")).unwrap_or_default();
    (mock, status)
}

#[test]
fn custom_website_rule_target_round_trips_through_the_core_store() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("rules.json");
    let described = rule(
        "c2",
        Target::CustomWebsiteRule {
            text: "Block shopping pages.".to_string(),
            yes_description: Some("Yes, it sells".to_string()),
            no_description: Some("No, it does not sell".to_string()),
        },
    );
    let store = NativeStore {
        version: 1,
        rules: vec![custom("c1", "Block gossip pages."), described, rule("a1", Target::SpecificApps { apps: vec!["notes".to_string()] })],
    };
    save(&path, &store).unwrap();
    assert_eq!(load(&path).unwrap(), store, "saving and loading changed the store");
    let raw: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(raw["rules"][0]["target"], json!({ "kind": "custom_website_rule", "text": "Block gossip pages." }));
    assert_eq!(raw["rules"][1]["target"]["yes_description"], "Yes, it sells");
    assert_eq!(raw["rules"][1]["target"]["no_description"], "No, it does not sell");
    save(&path, &load(&path).unwrap()).unwrap();
    assert_eq!(load(&path).unwrap(), store, "a second save dropped the new rule");

    let (ignored, _) = run_enforcer("custom", vec![custom("r1", "Block shopping pages.")]);
    assert!(ignored.terminated.is_empty(), "the enforcer closed apps for a website text rule");
    let (sites, status) = run_enforcer("sites", vec![rule("r1", Target::SpecificWebsites { sites: vec!["shop.test".to_string()] })]);
    assert!(sites.terminated.is_empty());
    assert!(status.contains("\"armed\": true") && status.contains("com.vivaldi.Vivaldi"), "the guard must judge the browser: {status}");
}
