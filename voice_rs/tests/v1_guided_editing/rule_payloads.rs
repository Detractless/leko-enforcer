use leko_core::models::Seal;
use serde_json::Value;

use crate::{site_rule, Thread};

fn line(node: &str, id: &str) -> String {
    format!(r#"{{"action":"footer_pick","node":"{node}","id":"{id}"}}"#)
}

fn two_rules() -> Thread {
    Thread::with(vec![site_rule("rule-001", "News", &["news.com"], Seal::NoSeal), site_rule("rule-002", "Video", &["youtube.com"], Seal::NoSeal)])
}

fn enabled(t: &Thread, id: &str) -> bool {
    t.saved().iter().find(|rule| rule.id == id).unwrap().enabled
}

fn names(t: &Thread) -> Vec<String> {
    t.saved().iter().map(|rule| rule.name.clone()).collect()
}

/// AC-006: "The reply card carries the Rule Form and Rules Table payloads, and the pill's field jumps and row actions apply cleanly."
#[test]
fn rule_form_and_rules_table_round_trip_with_field_and_row_actions() {
    // A guided create ends with the populated Rule Form for the new rule.
    let mut t = Thread::open();
    t.say("Block reddit for 1 hour");
    let form = t.payload().expect("a Rule Form")["rule_form"].clone();
    assert_eq!(form["rule_id"], "rule-001");
    let fields: Vec<&str> = form["fields"].as_array().unwrap().iter().map(|f| f["field"].as_str().unwrap()).collect();
    for field in ["name", "target", "schedule", "penalty", "pass", "seal"] {
        assert!(fields.contains(&field), "{field} in {fields:?}");
    }
    // A field jump opens edit mode on that field of that rule; the next sentence is its new value.
    assert!(t.pick(&line("rule_form", "jump:name")).is_some());
    assert_eq!(t.payload().unwrap()["rule_form"]["editing"], true);
    t.say("Study");
    assert_eq!(names(&t), ["Study"]);
    // Malformed lines and unknown fields are ignored without changing anything.
    let before = t.saved();
    for bad in ["not json at all", r#"{"action":"footer_pick"}"#, r#"{"action":"footer_pick","node":"rule_form"}"#, &line("rule_form", "jump:bogus"), &line("rule_form", "jump:"), &line("rules_table", "explode:rule-001"), &line("rules_table", "toggle")] {
        assert!(t.pick(bad).is_none(), "{bad} is ignored");
        assert_eq!(t.saved(), before, "{bad}");
    }

    // The Rules Table: a question gives the table, and each row action touches only its own rule.
    let mut t = two_rules();
    t.say("What rules do I have?");
    let rows = t.payload().expect("a Rules Table")["rules_table"]["rows"].clone();
    assert_eq!(rows.as_array().unwrap().len(), 2);
    let actions: Vec<&str> = rows[0]["actions"].as_array().unwrap().iter().map(|a| a.as_str().unwrap()).collect();
    assert_eq!(actions, ["edit", "rename", "toggle", "delete"]);
    assert!(t.pick(&line("rules_table", "toggle:rule-002")).is_some());
    assert_eq!((enabled(&t, "rule-001"), enabled(&t, "rule-002")), (true, false));
    assert!(t.pick(&line("rules_table", "toggle:rule-002")).is_some());
    assert!(enabled(&t, "rule-002"));
    assert!(matches!(t.payload().unwrap().get("rules_table"), Some(Value::Object(_))));
    // Rename and edit open edit mode on the row's own rule.
    assert!(t.pick(&line("rules_table", "rename:rule-002")).is_some());
    assert_eq!(t.ctx.dialog.frame.edit.as_ref().map(|mode| mode.rule_id.as_str()), Some("rule-002"));
    t.say("Clips");
    assert_eq!(names(&t), ["News", "Clips"]);
    assert!(t.pick(&line("rules_table", "edit:rule-001")).is_some());
    assert_eq!(t.ctx.dialog.frame.edit.as_ref().map(|mode| mode.rule_id.as_str()), Some("rule-001"));
    // A row that is gone changes nothing else.
    let before = t.saved();
    let reply = t.pick(&line("rules_table", "toggle:rule-009")).and_then(|turn| turn.speech).unwrap_or_default();
    assert!(!reply.is_empty() && t.saved() == before, "a missing row is answered and nothing else moves");
    // Delete asks first, then removes only that rule.
    let mut t = two_rules();
    assert!(t.pick(&line("rules_table", "delete:rule-001")).is_some());
    assert_eq!(t.saved().len(), 2, "delete asks before it removes");
    t.say("yes");
    let left = t.saved();
    assert_eq!((left.len(), left[0].id.as_str()), (1, "rule-002"));
    println!("rule_form_and_rules_table_round_trip_with_field_and_row_actions: ok");
}

/// A click on a row of the rules table is a message like Edit: it opens the rule's own card. That
/// card's switch is answered in place with the same card, and its way back brings the table.
#[test]
fn a_row_click_opens_the_rules_own_card_and_its_way_back_brings_the_table() {
    use leko_voice::conversation::footer::line::parse as footer_line;
    use leko_voice::conversation::rule_footer::rule_action::{answers_in_place, parse, words};
    let bubble = |node: &str, id: &str| footer_line(&line(node, id)).and_then(|l| parse(&l)).map(|action| words(&action));
    assert_eq!(bubble("rules_table", "show:rule-002").as_deref(), Some("show rule 002"));
    assert_eq!(bubble("rule_card", "list").as_deref(), Some("show rules"));
    assert_eq!(bubble("rule_card", "edit:rule-002").as_deref(), Some("edit rule 002"));
    for bad in [("rule_card", "show:rule-002"), ("rule_card", "rename:rule-002"), ("rule_card", "back"), ("rules_table", "list")] {
        assert_eq!(bubble(bad.0, bad.1), None, "{bad:?} is not a pick");
    }
    assert!(answers_in_place(&footer_line(&line("rule_card", "toggle:rule-002")).unwrap()), "the card's switch opens no bubble");
    assert!(!answers_in_place(&footer_line(&line("rules_table", "show:rule-002")).unwrap()), "a row click is a turn of its own");

    let mut t = two_rules();
    t.say("What rules do I have?");
    let clicked = std::time::Instant::now();
    let said = t.pick(&line("rules_table", "show:rule-002")).expect("the pick runs").speech.unwrap_or_default();
    let took = clicked.elapsed();
    println!("row click answered in {} microseconds", took.as_micros());
    assert!(took.as_millis() < 200, "a row click needs no model, so it answers at once: {took:?}");
    assert_eq!(said, "Here is Video.");
    let card = t.payload().expect("the rule's card");
    assert!(card.get("rules_table").is_none(), "not the table: {card}");
    let view = &card["rule_form"]["view"];
    assert_eq!((view["id"].as_str(), view["name"].as_str(), view["enabled"].as_bool()), (Some("rule-002"), Some("Video"), Some(true)));
    assert_eq!((view["target"].as_str(), view["seal"].as_str(), view["pass"].as_str()), (Some("youtube.com"), Some("N/A"), Some("N/A")));
    assert_eq!((card["rule_form"]["editing"].as_bool(), card["settle"]["text"].as_str()), (Some(false), Some("Showed Video.")));
    assert!(card.get("in_place").is_none(), "a new card, not a swap");

    // The switch on that card: the rule flips, nothing is said and the same card comes back.
    let turn = t.pick(&line("rule_card", "toggle:rule-002")).expect("the pick runs");
    assert_eq!((turn.speech, enabled(&t, "rule-001"), enabled(&t, "rule-002")), (None, true, false));
    let card = t.payload().expect("the same card");
    assert_eq!((card["in_place"].as_bool(), card["rule_form"]["view"]["enabled"].as_bool()), (Some(true), Some(false)));
    assert!(card.get("rules_table").is_none(), "the switch never brings the table: {card}");

    // The way back brings the table with its own line.
    let said = t.pick(&line("rule_card", "list")).expect("the pick runs").speech.unwrap_or_default();
    assert_eq!(said, "You have 2 rules. You can manage them below, or ask me to make a change.");
    assert_eq!(t.payload().unwrap()["rules_table"]["rows"].as_array().map(Vec::len), Some(2));

    // Edit and Delete on the card act as they do on a row; a rule that is gone changes nothing.
    assert!(t.pick(&line("rule_card", "edit:rule-001")).is_some());
    assert_eq!(t.ctx.dialog.frame.edit.as_ref().map(|mode| mode.rule_id.as_str()), Some("rule-001"));
    let before = t.saved();
    let reply = t.pick(&line("rules_table", "show:rule-009")).and_then(|turn| turn.speech).unwrap_or_default();
    assert!(!reply.is_empty() && t.saved() == before && t.payload().is_none(), "a missing rule is answered with no card");

    // A reply after a rule is saved carries the rule's fields but no card of its own.
    let mut made = Thread::open();
    made.say("Block reddit for 1 hour");
    assert!(made.payload().expect("a Rule Form")["rule_form"].get("view").is_none());
}

/// AC-007: "What rules do I have? gives a short count line and a table, never a list of every rule."
#[test]
fn rules_question_gives_one_sentence_and_a_table() {
    let mut t = two_rules();
    let reply = t.say("What rules do I have?");
    assert!(!reply.contains("News") && !reply.contains("Video"), "no rule is read out: {reply}");
    // The count, then where to change them (the wording asked for on 2026-12-22): two short sentences.
    assert_eq!(reply, "You have 2 rules. You can manage them below, or ask me to make a change.");
    assert_eq!(t.payload().unwrap()["rules_table"]["rows"].as_array().unwrap().len(), 2);

    // Many rules still give one sentence.
    let many = (1..=12).map(|n| site_rule(&format!("rule-{n:03}"), &format!("Rule Name {n}"), &["x.com"], Seal::NoSeal)).collect();
    let mut t = Thread::with(many);
    let reply = t.say("What rules do I have?");
    assert!(!reply.contains("Rule Name"), "{reply}");
    assert_eq!(reply, "You have 12 rules. You can manage them below, or ask me to make a change.");
    assert_eq!(t.payload().unwrap()["rules_table"]["rows"].as_array().unwrap().len(), 12);

    // No rules: one short sentence and an empty table.
    let mut t = Thread::open();
    let reply = t.say("What rules do I have?");
    assert_eq!(reply.matches(['.', '?', '!']).count(), 1, "{reply}");
    assert!(reply.split_whitespace().count() <= 12, "short: {reply}");
    assert_eq!(t.payload().unwrap()["rules_table"]["rows"].as_array().unwrap().len(), 0);
    println!("rules_question_gives_one_sentence_and_a_table: ok");
}

/// A guided create shows only the answered fields as chosen and names the step being asked.
#[test]
fn guided_create_marks_unanswered_fields_unchosen_and_names_the_active_step() {
    let mut t = Thread::open();
    t.walk(&["make a rule", "websites", "specific websites", "reddit.com"]);
    let form = t.payload().expect("a draft Rule Form while a step is asked")["rule_form"].clone();
    assert_eq!(form["active"], "schedule");
    let chosen: Vec<(String, bool)> = form["fields"].as_array().unwrap().iter().map(|f| (f["field"].as_str().unwrap().to_string(), f["chosen"].as_bool().unwrap())).collect();
    assert_eq!(chosen.iter().filter(|(_, c)| *c).map(|(k, _)| k.as_str()).collect::<Vec<_>>(), ["target"], "{chosen:?}");
    // A one-turn shortcut makes the rule at once: every field is real, and the form names no pending step.
    let mut t = Thread::open();
    t.say("Block reddit for 1 hour");
    let form = t.payload().unwrap()["rule_form"].clone();
    assert!(form.get("active").is_none() && form["fields"].as_array().unwrap().iter().all(|f| f.get("chosen").is_none()));
}
