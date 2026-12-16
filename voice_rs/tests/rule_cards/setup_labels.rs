use std::path::Path;

use leko_core::models::Seal;
use leko_voice::dialog::rule_draft::RuleDraft;
use leko_voice::dialog::rule_form::card_payloads::draft_card;

use crate::{site_rule, Thread};

const GROUPS: [(&str, &[&str]); 8] = [
    (
        "Chose what to limit.",
        &["ask_target_kind", "ask_app_kind", "ask_website_kind", "ask_device_action", "pick_site", "pick_app", "pick_topic", "speak_custom", "ask_which_app", "ask_term"],
    ),
    ("Picked the rule type.", &["ask_schedule", "ask_time_kind", "ask_usage_kind", "ask_time_period", "ask_session_period"]),
    (
        "Set the limit.",
        &["ask_time_limit", "ask_session_limit", "ask_time_limit_weekly", "ask_time_limit_monthly", "ask_session_limit_weekly", "ask_session_limit_monthly"],
    ),
    ("Set the hours.", &["ask_one_time_length", "ask_routine_hours", "ask_pomodoro"]),
    ("Chose what happens next.", &["ask_penalty"]),
    ("Chose the passes.", &["ask_pass_kind"]),
    ("Named the rule.", &["ask_rule_name"]),
    ("Chose shared or separate limits.", &["ask_limit_sharing"]),
];

/// The settle `{icon, text}` of the card a bare draft shows at `node`; None when it has no form.
fn settle_at(node: &str) -> Option<(String, String)> {
    let card = draft_card(&RuleDraft::default(), node, Path::new(""))?;
    Some((card["settle"]["icon"].as_str()?.to_string(), card["settle"]["text"].as_str()?.to_string()))
}

/// AC-001: "Every guided setup step shows the label of its group: what to limit -> "Chose what to limit.", rule type and period -> "Picked the rule type.", amount -> "Set the limit.", hours or block length -> "Set the hours.", penalty -> "Chose what happens next.", passes -> "Chose the passes.", name -> "Named the rule.", shared or separate -> "Chose shared or separate limits.""
#[test]
fn each_setup_step_has_its_group_label() {
    for (label, nodes) in GROUPS {
        for node in nodes {
            // ask_limit_sharing has no form step yet; its label is still in the table.
            let key = leko_voice::dialog::rule_form::payload::node_label_key(node).unwrap_or_else(|| panic!("{node} has no label"));
            assert_eq!(leko_voice::dialog::spec::say(key, &[]), label, "{node}");
            if *node != "ask_limit_sharing" {
                assert_eq!(settle_at(node), Some(("edit".to_string(), label.to_string())), "{node}");
            }
        }
    }
    println!("each_setup_step_has_its_group_label: ok");
}

/// AC-002: "In the daily-limit flow (rule type, then limit, then name) the three bubbles show three different labels, and no setup label contains the word "Asked"."
#[test]
fn daily_limit_flow_shows_three_different_labels() {
    let mut t = Thread::open();
    t.walk(&["make a rule", "websites", "specific websites"]);
    let mut seen: Vec<(String, String)> = Vec::new();
    let mut note = |t: &Thread| {
        let text = t.payload().map(|p| p["settle"]["text"].as_str().unwrap_or("").to_string()).unwrap_or_default();
        seen.push((t.node(), text));
    };
    for said in ["youtube.com", "usage limit", "daily", "30 minutes", "force close"] {
        t.say(said);
        note(&t);
    }
    let node_text = |node: &str| seen.iter().find(|(n, _)| n == node).map(|(_, text)| text.clone()).unwrap_or_default();
    assert_eq!(node_text("ask_usage_kind"), "Picked the rule type.", "{seen:?}");
    assert_eq!(node_text("ask_time_limit"), "Set the limit.", "{seen:?}");
    // The daily flow skips the penalty step, so its card is read straight from the draft.
    assert_eq!(settle_at("ask_penalty").map(|s| s.1).as_deref(), Some("Chose what happens next."));
    assert_eq!(node_text("ask_rule_name"), "Named the rule.", "{seen:?}");
    for (label, _) in GROUPS {
        assert!(!label.contains("Asked"), "{label}");
    }
    println!("daily_limit_flow_shows_three_different_labels: ok");
}

/// AC-003: "The website and app pickers still show their own count label, an edit still shows "Opened No_TV for editing." (with the rule's name), and a saved rule still shows "Showed No_TV." (with the rule's name)."
#[test]
fn picker_edit_and_saved_labels_are_unchanged() {
    let mut w = Thread::open();
    w.walk(&["make a rule", "websites", "specific websites"]);
    let text = w.payload().unwrap()["settle"]["text"].as_str().unwrap().to_string();
    assert!(text.starts_with("Showed ") && text.ends_with(" websites."), "{text}");

    let mut a = Thread::open();
    a.install(&[("Xcode", "com.apple.dt.Xcode")]);
    a.walk(&["make a rule", "apps", "specific apps"]);
    assert_eq!(a.payload().unwrap()["settle"]["text"], "Showed 1 apps.");

    let mut e = Thread::with(vec![site_rule("rule-001", "No_TV", &["tv.com"], Seal::NoSeal)]);
    e.pick(r#"{"action":"footer_pick","node":"rules_table","id":"edit:rule-001"}"#).expect("the pick runs");
    assert_eq!(e.payload().unwrap()["settle"]["text"], "Opened No_TV for editing.");

    let card = leko_voice::dialog::rule_form::payload::rule_form(&site_rule("rule-001", "No_TV", &["tv.com"], Seal::NoSeal), false);
    assert_eq!(card["settle"]["text"], "Showed No_TV.");
    println!("picker_edit_and_saved_labels_are_unchanged: ok");
}

/// AC-004: "Every setup label comes from maeve.toml, is at most 34 characters, ends in a period and uses the pencil icon."
#[test]
fn setup_labels_are_short_worded_and_use_the_pencil() {
    let toml = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("dialogue/maeve.toml")).unwrap();
    for (label, nodes) in GROUPS {
        assert!(label.chars().count() <= 34 && label.ends_with('.'), "{label}");
        assert!(toml.contains(&format!("\"{label}\"")), "{label} is not in maeve.toml");
        for node in nodes.iter().filter(|n| **n != "ask_limit_sharing") {
            assert_eq!(settle_at(node).map(|s| s.0), Some("edit".to_string()), "{node}");
        }
    }
    println!("setup_labels_are_short_worded_and_use_the_pencil: ok");
}

/// AC-005: "A step with no group (a node added later, or the review step) falls back to "Setting up a new rule." instead of showing an empty bubble."
#[test]
fn unknown_step_falls_back_to_the_general_label() {
    assert!(leko_voice::dialog::rule_form::payload::node_label_key("review_rule").is_none());
    assert_eq!(settle_at("review_rule"), Some(("edit".to_string(), "Setting up a new rule.".to_string())));
    assert!(leko_voice::dialog::rule_form::payload::node_label_key("ask_future_step").is_none());
    println!("unknown_step_falls_back_to_the_general_label: ok");
}
