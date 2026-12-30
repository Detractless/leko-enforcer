use std::path::Path;

use leko_core::models::{Penalty, Period, Seal, Sharing, UsageLimit};
use leko_voice::app_catalog::InstalledApp;
use leko_voice::dialog::rule_draft::{NameChoice, RuleDraft};
use leko_voice::dialog::rule_form::card_payloads::draft_card;

use crate::{site_rule, Thread};

/// The line of each question's card: what the card asked or showed, so the user's next message
/// reads as its answer. One line for each question; only the two reset questions share a line.
const FIXED: [(&str, &str); 26] = [
    ("ask_target_kind", "New rule: asked for the target."),
    ("ask_app_kind", "Asked which kind of app rule."),
    ("ask_website_kind", "Asked which kind of website rule."),
    ("ask_device_action", "Asked what the device should do."),
    ("pick_topic", "Asked which topic."),
    ("speak_custom", "Asked for the custom topic."),
    ("ask_which_app", "Asked which app you meant."),
    ("ask_schedule", "Asked for the schedule."),
    ("ask_time_kind", "Asked which time schedule."),
    ("ask_usage_kind", "Asked which usage limit."),
    ("ask_one_time_length", "Asked how long it should last."),
    ("ask_routine_hours", "Asked for the days and hours."),
    ("ask_pomodoro", "Asked which pomodoro."),
    ("ask_time_period", "Asked how often it resets."),
    ("ask_session_period", "Asked how often it resets."),
    ("ask_time_limit", "Asked for the minutes a day."),
    ("ask_time_limit_weekly", "Asked for the minutes a week."),
    ("ask_time_limit_monthly", "Asked for the minutes a month."),
    ("ask_session_limit", "Asked for the sessions a day."),
    ("ask_session_limit_weekly", "Asked for the sessions a week."),
    ("ask_session_limit_monthly", "Asked for the sessions a month."),
    ("ask_limit_sharing", "Asked about sharing the limit."),
    ("ask_penalty", "Asked for the penalty."),
    ("ask_rule_name", "Asked for the rule name."),
    ("review_rule", "Showed the rule to review."),
    ("ask_pass_kind", "Asked what earns the pass."),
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

/// AC-001, reworded twice: every guided setup step shows what its card asked or showed, whatever
/// the draft already holds, and a step opened again from the review card says "again".
#[test]
fn each_setup_step_has_its_group_label() {
    let held = RuleDraft {
        apps: vec![app("Sketchpad")],
        usage: daily(30),
        penalty: Some(Penalty::ForceClosePenalty),
        name: Some(NameChoice::Typed("Focus".into())),
        ..RuleDraft::default()
    };
    for (node, label) in FIXED {
        assert_eq!(settle_at(node), Some(("edit".to_string(), label.to_string())), "{node}");
        assert_eq!(text_of(&held, node), label, "{node} with answers held");
    }
    let again = RuleDraft { returning: true, ..held };
    assert_eq!(text_of(&again, "ask_target_kind"), "Asked for the target again.");
    assert_eq!(text_of(&again, "ask_schedule"), "Asked for the schedule again.");
    assert_eq!(text_of(&again, "ask_penalty"), "Asked for the penalty again.");
    assert_eq!(text_of(&again, "ask_rule_name"), "Asked for the rule name again.");
    // A question under a reopened step has no "again" line of its own.
    assert_eq!(text_of(&again, "ask_app_kind"), "Asked which kind of app rule.");
    assert_eq!(text_of(&again, "review_rule"), "Showed the rule to review.");
    println!("each_setup_step_has_its_group_label: ok");
}

/// The settle texts a thread leaves, one for each thing said, with the question open after it.
fn lines(t: &mut Thread, said: &[&str]) -> Vec<(String, String)> {
    let mut seen = Vec::new();
    for said in said {
        t.say(said);
        let text = t.payload().map(|p| p["settle"]["text"].as_str().unwrap_or("").to_string()).unwrap_or_default();
        seen.push((t.node(), text));
    }
    seen
}

/// AC-002, reworded twice: in the daily-limit flow every bubble from the empty rules list to the
/// saved rule shows its own line and no two are the same. Each line says what the card asked or
/// showed; the older rule that no line holds the word "Asked" is gone with the user's approval.
#[test]
fn daily_limit_flow_shows_three_different_labels() {
    let mut t = Thread::open();
    let said = ["What rules do I have?", "yes", "websites", "specific websites", "youtube.com", "usage limit", "daily", "30 minutes", "Focus", "save"];
    let seen = lines(&mut t, &said);
    let node_text = |node: &str| seen.iter().find(|(n, _)| n == node).map(|(_, text)| text.clone()).unwrap_or_default();
    assert_eq!(seen[0], ("offer_first_rule".to_string(), "No rules. Offered to make one.".to_string()), "{seen:?}");
    assert_eq!(t.payload().map(|p| p["settle"]["icon"].clone()), Some(serde_json::json!("check")), "the saved rule keeps its check");
    assert_eq!(node_text("ask_target_kind"), "New rule: asked for the target.", "{seen:?}");
    assert_eq!(node_text("ask_website_kind"), "Asked which kind of website rule.", "{seen:?}");
    let picker = node_text("pick_site");
    assert!(picker.starts_with("Showed ") && picker.ends_with(" websites to pick from."), "{seen:?}");
    assert_eq!(node_text("ask_schedule"), "Asked for the schedule.", "{seen:?}");
    assert_eq!(node_text("ask_usage_kind"), "Asked which usage limit.", "{seen:?}");
    assert_eq!(node_text("ask_time_limit"), "Asked for the minutes a day.", "{seen:?}");
    // The daily website flow skips the penalty step, so the name question follows the limit.
    assert_eq!(node_text("ask_rule_name"), "Asked for the rule name.", "{seen:?}");
    assert_eq!(node_text("review_rule"), "Showed the rule to review.", "{seen:?}");
    assert_eq!(seen.last().map(|(_, text)| text.as_str()), Some("Created Focus."), "{seen:?}");
    for (index, (_, text)) in seen.iter().enumerate() {
        assert!(!text.is_empty(), "{seen:?}");
        assert!(!seen[..index].iter().any(|(_, earlier)| earlier == text), "\"{text}\" shows twice: {seen:?}");
    }

    // The pass question asked with the saved rule's card leaves its own line.
    let mut p = Thread::open();
    let seen = lines(&mut p, &["make a rule", "websites", "specific websites", "youtube.com", "usage limit", "daily", "30 minutes", "Focus", "add a pass"]);
    assert_eq!(seen.last(), Some(&("ask_pass_kind".to_string(), "Asked what earns the pass.".to_string())), "{seen:?}");
    println!("daily_limit_flow_shows_three_different_labels: ok");
}

/// AC-003, reworded twice: a picker shows its own count line with the apps icon, an edit still
/// shows "Opened No_TV for editing." and a rule opened from the list still shows "Showed No_TV.";
/// the seal question carries the pencil, since nothing is sealed yet.
#[test]
fn picker_edit_and_saved_labels_are_unchanged() {
    let mut w = Thread::open();
    w.walk(&["make a rule", "websites", "specific websites"]);
    let sites = w.payload().unwrap()["target_picker"]["items"].as_array().map_or(0, Vec::len);
    assert_eq!(w.payload().unwrap()["settle"], serde_json::json!({ "icon": "apps", "text": format!("Showed {sites} websites to pick from.") }));

    let mut a = Thread::open();
    a.install(&[("Xcode", "com.apple.dt.Xcode")]);
    a.walk(&["make a rule", "apps", "specific apps"]);
    assert_eq!(a.payload().unwrap()["settle"], serde_json::json!({ "icon": "apps", "text": "Showed 1 app to pick from." }));
    let seal = leko_voice::dialog::rule_form::card_payloads::seal_confirm("confirm_seal_countdown", "No_TV", "tv.com", "10 minute countdown");
    assert_eq!(seal["settle"], serde_json::json!({ "icon": "edit", "text": "Asked to confirm sealing No_TV." }));
    assert_eq!(leko_voice::dialog::rule_form::card_payloads::rules_settle(0)["text"], "Found no rules.");

    let mut e = Thread::with(vec![site_rule("rule-001", "No_TV", &["tv.com"], Seal::NoSeal)]);
    e.pick(r#"{"action":"footer_pick","node":"rules_table","id":"edit:rule-001"}"#).expect("the pick runs");
    assert_eq!(e.payload().unwrap()["settle"]["text"], "Opened No_TV for editing.");

    let card = leko_voice::dialog::rule_form::payload::rule_form(&site_rule("rule-001", "No_TV", &["tv.com"], Seal::NoSeal), false);
    assert_eq!(card["settle"]["text"], "Showed No_TV.");
    println!("picker_edit_and_saved_labels_are_unchanged: ok");
}

/// AC-004, reworded twice: every setup line comes from maeve.toml, is at most 34 characters and
/// uses the pencil icon; a line a wording file makes longer is cut and ends in an ellipsis.
#[test]
fn setup_labels_are_short_worded_and_use_the_pencil() {
    use leko_voice::dialog::rule_form::card_payloads::short;
    let toml = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../core/dialogue/maeve.toml")).unwrap();
    for (node, label) in FIXED {
        assert!(label.chars().count() <= 34, "{label}");
        assert!(toml.contains(&format!("\"{label}\"")), "{label} is not in maeve.toml");
        assert_eq!(settle_at(node).map(|s| s.0), Some("edit".to_string()), "{node}");
    }
    // Every shipped setup line fits, the picker lines with a count of four digits too.
    for line in toml.lines().filter(|line| line.starts_with("settle_at_") || line.starts_with("settle_shown_")) {
        let text = line.split('"').nth(1).unwrap_or_default().replace("{n}", "1000");
        assert!(!text.is_empty() && text.chars().count() <= 34 && text.ends_with('.'), "{line}");
    }
    let cut = short("edit", "Asked for something with far too many words.".to_string());
    let text = cut["text"].as_str().unwrap_or_default();
    assert_eq!((text, text.chars().count()), ("Asked for something with far too \u{2026}", 34));
    assert_eq!(short("edit", "Asked which topic.".to_string())["text"], "Asked which topic.");
    println!("setup_labels_are_short_worded_and_use_the_pencil: ok");
}

/// AC-005, reworded twice: a step with no line of its own falls back to "Setting up a new rule."
/// instead of showing an empty bubble. A picker's form is one of them: its own line comes with
/// the picker list, not with the form.
#[test]
fn unknown_step_falls_back_to_the_general_label() {
    let general = Some(("edit".to_string(), "Setting up a new rule.".to_string()));
    for node in ["pick_app", "pick_site", "ask_term"] {
        if let Some(settle) = settle_at(node) {
            assert_eq!(Some(settle), general, "{node}");
        }
    }
    assert_eq!(settle_at("pick_site"), general);
    assert!(settle_at("ask_future_step").is_none(), "a node that is not a form step has no card");
    println!("unknown_step_falls_back_to_the_general_label: ok");
}
