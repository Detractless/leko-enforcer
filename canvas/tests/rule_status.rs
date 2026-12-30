//! What Rule Details shows about a rule the blocker has: the same numbers as the command line tool.

mod drawn_parts;

use std::path::Path;

use chrono::Duration;
use drawn_parts::{closing, noon, part, sites};
use leko_canvas::rule_publishing::{Desk, Outcome};
use leko_canvas::rule_status::{report, Drawn, RuleState};
use leko_canvas::rule_translation::Part;
use leko_canvas::workspace_file::WorkspaceFile;
use leko_core::domain::usage_eval::{compute_countdowns, period_key};
use leko_core::models::schedule::Period;
use leko_core::services::{usage_state, PassStateFile, RuleUsage, UsageStateFile};
use leko_core::store::load;
use leko_core::Moment;
use serde_json::json;

const STAMP: &str = "2027-01-04T17:00:00+00:00";

fn publish(folder: &Path, parts: &[Part]) {
    let mut canvas = WorkspaceFile::open(folder, STAMP);
    let mut desk = Desk { canvas: &mut canvas, rules_path: &folder.join("rules.json"), at: &noon() };
    assert_eq!(desk.publish("a", parts, &[]).outcome, Outcome::Saved);
}

fn state_at(folder: &Path, parts: &[Part], moment: &Moment) -> RuleState {
    let canvas = WorkspaceFile::open(folder, STAMP);
    let drawn = [Drawn { uid: "a".to_string(), parts: parts.to_vec() }];
    report(&drawn, &canvas, &folder.join("rules.json"), &[], moment).unwrap().rules.remove("a").unwrap()
}

/// Saves the usage the blocker would have counted, and gives it back.
fn use_up(folder: &Path, active_seconds: u64, sessions: u32) -> UsageStateFile {
    let rules_path = folder.join("rules.json");
    let id = load(&rules_path).unwrap().rules[0].id.clone();
    let used = RuleUsage { rule_id: id.clone(), period_key: period_key(Period::Daily, &noon().moment), active_seconds, sessions, ..RuleUsage::default() };
    let mut usage = UsageStateFile::default();
    usage.rules.insert(id, used);
    std::fs::write(usage_state::state_path(&rules_path), serde_json::to_vec(&usage).unwrap()).unwrap();
    usage
}

fn limited() -> Vec<Part> {
    let limit = json!({ "LIMIT_AMOUNT": 30, "LIMIT_UNIT": "Minutes", "PERIOD": "Daily", "SHARING": "Shared" });
    closing("Limit", sites("youtube.com"), vec![part("leko_time_limit", limit)])
}

#[test]
fn the_time_left_matches_the_shared_countdown() {
    let dir = tempfile::tempdir().unwrap();
    publish(dir.path(), &limited());
    let moment = noon().moment;
    for used in [0, 600, 1_799] {
        let usage = use_up(dir.path(), used, 0);
        let rules = load(&dir.path().join("rules.json")).unwrap().rules;
        let shared = compute_countdowns(&rules, &usage, &PassStateFile::default(), &moment);
        let expected = shared.countdowns.iter().find(|item| item.transition == "Exhausts").map(|item| item.remaining_seconds);
        let state = state_at(dir.path(), &limited(), &moment);
        let shown = state.timers.iter().find(|timer| timer.what == "Time left before blocking").and_then(|timer| timer.seconds);
        assert_eq!(shown, Some(1_800 - used), "{:?}", state.timers);
        assert_eq!(shown, expected);
        assert!(state.enforced && state.line.contains("isn’t used up"), "{}", state.line);
    }
    use_up(dir.path(), 1_800, 0);
    let spent = state_at(dir.path(), &limited(), &moment);
    assert_eq!(spent.line, "Leko applies this rule now.");
    assert!(spent.timers.iter().all(|timer| timer.what != "Time left before blocking"), "{:?}", spent.timers);
}

#[test]
fn sessions_left_are_counted_down() {
    let dir = tempfile::tempdir().unwrap();
    let parts = closing("Visits", sites("youtube.com"), vec![part("leko_session_limit", json!({ "MAX": 3, "PERIOD": "Daily" }))]);
    publish(dir.path(), &parts);
    use_up(dir.path(), 0, 1);
    let state = state_at(dir.path(), &parts, &noon().moment);
    let shown = state.timers.iter().find(|timer| timer.what == "Sessions left").and_then(|timer| timer.text.as_deref());
    assert_eq!(shown, Some("2 of 3"));
}

#[test]
fn a_changed_drawing_and_a_rule_leko_does_not_have_are_told_apart() {
    let dir = tempfile::tempdir().unwrap();
    let moment = noon().moment;
    let not_yet = state_at(dir.path(), &limited(), &moment);
    assert!(!not_yet.enforced && !not_yet.changed && not_yet.missing.is_empty() && not_yet.line.is_empty());

    publish(dir.path(), &limited());
    let mut renamed = limited();
    renamed[2].label = "Another name for the same part".to_string();
    assert!(!state_at(dir.path(), &limited(), &moment).changed && !state_at(dir.path(), &renamed, &moment).changed);
    let edited = [limited(), vec![part("leko_mute", json!({}))]].concat();
    let state = state_at(dir.path(), &edited, &moment);
    assert!(state.enforced && state.changed && state.missing[0].part == "leko_mute", "{state:?}");
}

#[test]
fn a_pomodoro_rule_offers_a_session_until_one_runs() {
    let dir = tempfile::tempdir().unwrap();
    let focus = json!({ "WORK": 25, "WORK_UNIT": "Minutes", "BREAK": 5, "BREAK_UNIT": "Minutes", "CYCLES": 4 });
    let parts = closing("Focus", sites("youtube.com"), vec![part("leko_pomodoro", focus)]);
    publish(dir.path(), &parts);
    assert!(state_at(dir.path(), &parts, &noon().moment).session);
    let mut canvas = WorkspaceFile::open(dir.path(), STAMP);
    let mut desk = Desk { canvas: &mut canvas, rules_path: &dir.path().join("rules.json"), at: &noon() };
    assert_eq!(desk.start_session("a").outcome, Outcome::Saved);
    let mut soon = noon().moment;
    soon.utc += Duration::minutes(10);
    let running = state_at(dir.path(), &parts, &soon);
    assert!(!running.session && !running.changed && running.line == "Leko applies this rule now.", "{running:?}");
    assert!(running.timers.iter().any(|timer| timer.seconds == Some(900)), "{:?}", running.timers);
}

#[test]
fn an_unreadable_rules_file_is_reported_and_never_shown_as_free() {
    let dir = tempfile::tempdir().unwrap();
    publish(dir.path(), &limited());
    std::fs::write(dir.path().join("rules.json"), "{\"broken").unwrap();
    let canvas = WorkspaceFile::open(dir.path(), STAMP);
    assert!(report(&[], &canvas, &dir.path().join("rules.json"), &[], &noon().moment).is_err());
}
