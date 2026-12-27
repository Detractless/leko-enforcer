use std::path::Path;

use leko_core::models::{DeviceAction, Penalty, Period, Seal, Sharing, UsageLimit, Window};
use leko_voice::app_catalog::InstalledApp;
use leko_voice::dialog::rule_draft::{NameChoice, RuleDraft};
use leko_voice::dialog::rule_form::card_payloads::draft_card;

use crate::{site_rule, Thread};

/// The line of each question whose card needs nothing from the draft: what the answer that led
/// to the question set. It used to name the question itself, so one line showed up to 10 times.
const FIXED: [(&str, &str); 21] = [
    ("ask_target_kind", "Started a new rule."),
    ("ask_app_kind", "Target: Apps"),
    ("ask_website_kind", "Target: Websites"),
    ("ask_device_action", "Target: Whole Device"),
    ("pick_app", "App rule: Specific Apps"),
    ("pick_site", "Website rule: Specific Websites"),
    ("pick_topic", "Website rule: Topic-Detected"),
    ("speak_custom", "Website rule: Custom"),
    ("ask_time_kind", "Schedule: Time-Based"),
    ("ask_usage_kind", "Schedule: Usage-Based"),
    ("ask_one_time_length", "Time schedule: One-Time"),
    ("ask_routine_hours", "Time schedule: Routine"),
    ("ask_pomodoro", "Time schedule: Pomodoro"),
    ("ask_time_period", "Usage limit: Time Limit"),
    ("ask_session_period", "Usage limit: Session Limit"),
    ("ask_time_limit", "Resets: Daily"),
    ("ask_time_limit_weekly", "Resets: Weekly"),
    ("ask_time_limit_monthly", "Resets: Monthly"),
    ("ask_session_limit", "Resets: Daily"),
    ("ask_session_limit_weekly", "Resets: Weekly"),
    ("ask_session_limit_monthly", "Resets: Monthly"),
];

/// The settle `(icon, text)` of the card `draft` shows at `node`; None when it has no form.
fn settle_of(draft: &RuleDraft, node: &str) -> Option<(String, String)> {
    let card = draft_card(draft, node, Path::new(""))?;
    Some((card["settle"]["icon"].as_str()?.to_string(), card["settle"]["text"].as_str()?.to_string()))
}

/// The settle of the card a bare draft shows at `node`.
fn settle_at(node: &str) -> Option<(String, String)> {
    settle_of(&RuleDraft::default(), node)
}

/// The text of the card `draft` shows at `node`.
fn text_of(draft: &RuleDraft, node: &str) -> String {
    settle_of(draft, node).map(|settle| settle.1).unwrap_or_default()
}

fn app(name: &str) -> InstalledApp {
    InstalledApp { name: name.into(), file_name: name.into(), bundle_id: format!("com.example.{name}"), path: format!("/Applications/{name}.app").into(), running: false }
}

fn daily(minutes: u32) -> Option<UsageLimit> {
    Some(UsageLimit::TimeLimit { minutes, period: Period::Daily, sharing: Sharing::Shared })
}

/// AC-001, reworded: every guided setup step shows what the message before it set, with a colon
/// after the name as in the forms: the kind of target, the kind of rule, the target itself, the
/// schedule, the limit, the penalty and the name.
#[test]
fn each_setup_step_has_its_group_label() {
    for (node, label) in FIXED {
        assert_eq!(settle_at(node), Some(("edit".to_string(), label.to_string())), "{node}");
    }
    let allow = RuleDraft { allow_only: true, ..RuleDraft::default() };
    assert_eq!(text_of(&allow, "pick_app"), "App rule: Allow-Only Apps");
    assert_eq!(text_of(&allow, "pick_site"), "Website rule: Allow-Only Websites");

    let apps = RuleDraft { apps: vec![app("Sketchpad")], ..RuleDraft::default() };
    assert_eq!(settle_of(&apps, "ask_schedule"), Some(("apps".into(), "Apps: Sketchpad".into())));
    let sites = RuleDraft { sites: vec!["example.com".into(), "example.org".into(), "example.net".into()], ..RuleDraft::default() };
    assert_eq!(settle_of(&sites, "ask_schedule"), Some(("apps".into(), "Websites: example.com +2".into())));
    let topic = RuleDraft { packs: vec!["games".into()], ..RuleDraft::default() };
    assert_eq!(settle_of(&topic, "ask_schedule"), Some(("edit".into(), "Topic: Gaming".into())));
    let device = RuleDraft { device: Some(DeviceAction::LockScreen), ..RuleDraft::default() };
    assert_eq!(text_of(&device, "ask_time_kind"), "Device: Lock Screen");

    let limit = RuleDraft { usage: daily(30), ..apps.clone() };
    assert_eq!(text_of(&limit, "ask_penalty"), "Limit: 30 minutes a day");
    assert_eq!(text_of(&limit, "ask_limit_sharing"), "Limit: 30 minutes a day");
    let sessions = RuleDraft { usage: Some(UsageLimit::SessionLimit { max_sessions: 3, period: Period::Weekly }), ..apps.clone() };
    assert_eq!(text_of(&sessions, "ask_penalty"), "Limit: 3 sessions a week");
    let once = RuleDraft { usage: Some(UsageLimit::SessionLimit { max_sessions: 1, period: Period::Daily }), ..apps.clone() };
    assert_eq!(text_of(&once, "ask_penalty"), "Limit: 1 session a day");
    assert_eq!(text_of(&RuleDraft { minutes: Some(120), ..apps.clone() }, "ask_penalty"), "Length: 2 hours");
    assert_eq!(text_of(&RuleDraft { always_on: true, ..sites.clone() }, "ask_rule_name"), "Time schedule: Always On");
    assert_eq!(text_of(&RuleDraft { pomodoro: true, ..sites.clone() }, "ask_rule_name"), "Pomodoro: 25 / 5 x 4");
    let routine = RuleDraft { routine: Some((vec![1, 2, 3, 4, 5], Window { start_minute: 540, end_minute: 1020 })), ..sites.clone() };
    let hours = text_of(&routine, "ask_rule_name");
    assert!(hours.starts_with("Hours: ") && hours.contains(" to ") && hours.chars().count() <= 34, "{hours}");

    let penalty = RuleDraft { penalty: Some(Penalty::ForceClosePenalty), ..limit.clone() };
    assert_eq!(text_of(&penalty, "ask_rule_name"), "Penalty: Force Close");
    assert_eq!(text_of(&RuleDraft { sharing_asked: true, ..RuleDraft { usage: daily(30), ..sites.clone() } }, "ask_rule_name"), "Limit: Shared");
    let named = RuleDraft { name: Some(NameChoice::Typed("Focus".into())), ..penalty.clone() };
    assert_eq!(text_of(&named, "review_rule"), "Rule name: Focus");

    // A step opened again from the review card says so, and the review it returns to says what
    // that answer set instead of the name a second time.
    assert_eq!(text_of(&RuleDraft { returning: true, penalty: None, ..named.clone() }, "ask_penalty"), "Reopened: Penalty");
    assert_eq!(text_of(&RuleDraft { returning: true, ..named.clone() }, "ask_target_kind"), "Reopened: Target");
    assert_eq!(text_of(&RuleDraft { reopened: Some("penalty"), ..named.clone() }, "review_rule"), "Penalty: Force Close");
    assert_eq!(text_of(&RuleDraft { reopened: Some("schedule"), ..named.clone() }, "review_rule"), "Limit: 30 minutes a day");
    assert_eq!(text_of(&RuleDraft { reopened: Some("target"), ..named }, "review_rule"), "Apps: Sketchpad");
    println!("each_setup_step_has_its_group_label: ok");
}

/// AC-002, reworded: in the daily-limit flow every bubble from the first question to the saved
/// rule shows its own line, no two are the same, and no setup line contains the word "Asked".
#[test]
fn daily_limit_flow_shows_three_different_labels() {
    let mut t = Thread::open();
    let mut seen: Vec<(String, String)> = Vec::new();
    for said in ["make a rule", "websites", "specific websites", "youtube.com", "usage limit", "daily", "30 minutes", "Focus", "save"] {
        t.say(said);
        let text = t.payload().map(|p| p["settle"]["text"].as_str().unwrap_or("").to_string()).unwrap_or_default();
        seen.push((t.node(), text));
    }
    let node_text = |node: &str| seen.iter().find(|(n, _)| n == node).map(|(_, text)| text.clone()).unwrap_or_default();
    assert_eq!(node_text("ask_target_kind"), "Started a new rule.", "{seen:?}");
    assert_eq!(node_text("ask_website_kind"), "Target: Websites", "{seen:?}");
    assert_eq!(node_text("pick_site"), "Website rule: Specific Websites", "{seen:?}");
    assert_eq!(node_text("ask_schedule"), "Websites: youtube.com", "{seen:?}");
    assert_eq!(node_text("ask_usage_kind"), "Schedule: Usage-Based", "{seen:?}");
    assert_eq!(node_text("ask_time_limit"), "Resets: Daily", "{seen:?}");
    // The daily website flow skips the penalty step, so the name question follows the limit.
    assert_eq!(node_text("ask_rule_name"), "Limit: 30 minutes a day", "{seen:?}");
    assert_eq!(node_text("review_rule"), "Rule name: Focus", "{seen:?}");
    assert_eq!(seen.last().map(|(_, text)| text.as_str()), Some("Created Focus."), "{seen:?}");
    for (index, (_, text)) in seen.iter().enumerate() {
        assert!(!text.is_empty() && !text.contains("Asked"), "{seen:?}");
        assert!(!seen[..index].iter().any(|(_, earlier)| earlier == text), "\"{text}\" shows twice: {seen:?}");
    }
    println!("daily_limit_flow_shows_three_different_labels: ok");
}

/// AC-003, reworded: a picker shows the kind of rule the user chose in place of a count, an edit
/// still shows "Opened No_TV for editing." and a rule opened from the list still shows "Showed
/// No_TV."; the seal question carries the pencil, since nothing is sealed yet.
#[test]
fn picker_edit_and_saved_labels_are_unchanged() {
    let mut w = Thread::open();
    w.walk(&["make a rule", "websites", "specific websites"]);
    assert_eq!(w.payload().unwrap()["settle"], serde_json::json!({ "icon": "edit", "text": "Website rule: Specific Websites" }));

    let mut a = Thread::open();
    a.install(&[("Xcode", "com.apple.dt.Xcode")]);
    a.walk(&["make a rule", "apps", "specific apps"]);
    assert_eq!(a.payload().unwrap()["settle"]["text"], "App rule: Specific Apps");
    let seal = leko_voice::dialog::rule_form::card_payloads::seal_confirm("confirm_seal_countdown", "No_TV", "tv.com", "10 minute countdown");
    assert_eq!(seal["settle"], serde_json::json!({ "icon": "edit", "text": "Asked to confirm sealing No_TV." }));
    assert_eq!(leko_voice::dialog::rule_form::card_payloads::rules_settle(0)["text"], "No rules yet.");

    let mut e = Thread::with(vec![site_rule("rule-001", "No_TV", &["tv.com"], Seal::NoSeal)]);
    e.pick(r#"{"action":"footer_pick","node":"rules_table","id":"edit:rule-001"}"#).expect("the pick runs");
    assert_eq!(e.payload().unwrap()["settle"]["text"], "Opened No_TV for editing.");

    let card = leko_voice::dialog::rule_form::payload::rule_form(&site_rule("rule-001", "No_TV", &["tv.com"], Seal::NoSeal), false);
    assert_eq!(card["settle"]["text"], "Showed No_TV.");
    println!("picker_edit_and_saved_labels_are_unchanged: ok");
}

/// AC-004, reworded: every setup line comes from maeve.toml, is at most 34 characters and uses
/// the pencil icon; a line made longer by a long name is cut and ends in an ellipsis.
#[test]
fn setup_labels_are_short_worded_and_use_the_pencil() {
    let toml = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("dialogue/maeve.toml")).unwrap();
    for (node, label) in FIXED {
        assert!(label.chars().count() <= 34, "{label}");
        assert!(toml.contains(&format!("\"{label}\"")), "{label} is not in maeve.toml");
        assert_eq!(settle_at(node).map(|s| s.0), Some("edit".to_string()), "{node}");
    }
    let long = RuleDraft { name: Some(NameChoice::Typed("A very long name for one small rule".into())), ..RuleDraft::default() };
    let text = text_of(&long, "review_rule");
    assert_eq!((text.as_str(), text.chars().count()), ("Rule name: A very long name for o\u{2026}", 34));
    println!("setup_labels_are_short_worded_and_use_the_pencil: ok");
}

/// AC-005, reworded: a step with no line of its own, or one whose value the draft does not hold
/// yet, falls back to "Setting up a new rule." instead of showing an empty bubble.
#[test]
fn unknown_step_falls_back_to_the_general_label() {
    let general = Some(("edit".to_string(), "Setting up a new rule.".to_string()));
    for node in ["ask_which_app", "ask_term", "ask_pass_kind", "ask_schedule", "ask_penalty", "ask_rule_name", "ask_limit_sharing"] {
        if let Some(settle) = settle_at(node) {
            assert_eq!(Some(settle), general, "{node}");
        }
    }
    assert_eq!(settle_at("ask_penalty"), general);
    assert!(settle_at("review_rule").is_some_and(|(icon, text)| icon == "edit" && text.starts_with("Rule name: ")));
    assert!(settle_at("ask_future_step").is_none(), "a node that is not a form step has no card");
    println!("unknown_step_falls_back_to_the_general_label: ok");
}
