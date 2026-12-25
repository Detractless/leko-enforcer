//! rule-descriptions: the plain description, the user's own words, the 200 character limit and the
//! rule that a description follows its rule and not its id. Every rule here is made up.

use leko_core::models::{Schedule, Seal, TimeBasedSchedule, Window};
use leko_core::store::description_file;
use leko_core::TechnologyManagementRule as Rule;
use leko_voice::conversation::time_style::{pretend, TimeStyle};
use serde_json::Value;

use crate::{site_rule, Thread};

fn line(node: &str, id: &str) -> String {
    format!(r#"{{"action":"footer_pick","node":"{node}","id":"{id}"}}"#)
}

fn weekday_video() -> Rule {
    let mut rule = site_rule("rule-002", "Video", &["youtube.com"], Seal::NoSeal);
    rule.schedule = Schedule {
        time_based: TimeBasedSchedule::RoutineSchedule { days: vec![1, 2, 3, 4, 5], windows: vec![Window { start_minute: 540, end_minute: 1020 }] },
        usage_based: None,
    };
    rule
}

fn rules() -> Vec<Rule> {
    vec![site_rule("rule-001", "News", &["news.com"], Seal::NoSeal), weekday_video()]
}

/// The description the rules table shows for `id`, and whether the user wrote it.
fn shown(t: &mut Thread, id: &str) -> (String, bool) {
    t.say("What rules do I have?");
    let table = t.payload().expect("the rules table");
    let row = table["rules_table"]["rows"].as_array().unwrap().iter().find(|r| r["id"] == id).expect("the row").clone();
    (row["description"].as_str().unwrap().to_string(), row["own"].as_bool().unwrap())
}

fn field_of(card: &Value, field: &str) -> Value {
    card["rule_form"]["fields"].as_array().unwrap().iter().find(|f| f["field"] == field).cloned().unwrap_or(Value::Null)
}

/// AC-004: "A rule without its own description shows a plain one made from the rule."
#[test]
fn a_rule_without_a_description_gets_a_plain_one_from_the_rule() {
    let _style = pretend(TimeStyle::Hour12, false);
    let mut t = Thread::with(rules());
    assert_eq!(shown(&mut t, "rule-002"), ("Closes youtube.com on weekdays, 9:00 AM to 5:00 PM.".to_string(), false));
    assert_eq!(shown(&mut t, "rule-001").0, "Closes news.com all the time.");

    // The plain one follows the Time style.
    let _day = pretend(TimeStyle::Hour24, false);
    assert_eq!(shown(&mut t, "rule-002").0, "Closes youtube.com on weekdays, 09:00 to 17:00.");

    // It follows the rule: a changed schedule and a rule that is off change the words, nothing is saved.
    t.say("change Video to always on");
    assert_eq!(shown(&mut t, "rule-002").0, "Closes youtube.com all the time.");
    t.say("turn off Video");
    assert_eq!(shown(&mut t, "rule-002").0, "Closes youtube.com all the time (turned off).");
    assert!(!description_file::path_for(&t.rules).exists(), "a plain description is never saved");

    // Many targets read as a count, a Force Minimize penalty as its own verb, and 200 characters at most.
    let mut many = site_rule("rule-009", "Many", &[], Seal::NoSeal);
    many.target = leko_core::models::Target::SpecificWebsites { sites: (1..=21).map(|n| format!("site{n}.com")).collect() };
    many.penalty = Some(leko_core::models::Penalty::ForceMinimize);
    let mut u = Thread::with(vec![many]);
    assert_eq!(shown(&mut u, "rule-009").0, "Minimizes 21 websites all the time.");
}

/// AC-005: "Saving the change keeps it word for word."
#[test]
fn the_users_words_are_saved_as_they_are() {
    let mut t = Thread::with(rules());
    let before = std::fs::read(&t.rules).unwrap();
    let reply = t.say("describe Video as Keeps me OFF video, at work!! \u{1F3AC}");
    assert!(reply.starts_with("Done."), "{reply}");
    assert_eq!(shown(&mut t, "rule-002"), ("Keeps me OFF video, at work!! \u{1F3AC}".to_string(), true));
    assert_eq!(std::fs::read(&t.rules).unwrap(), before, "the rules file is not rewritten");
    assert_eq!(shown(&mut t, "rule-001").1, false, "another rule is not touched");

    // On the edit card, a line break becomes one paragraph and clearing brings the plain words back.
    t.pick(&line("rules_table", "edit:rule-002")).expect("the edit card opens");
    let card = t.payload().unwrap();
    assert_eq!(field_of(&card, "description")["value"], "Keeps me OFF video, at work!! \u{1F3AC}");
    t.say("set the description of Video to Short\nlines  here");
    assert_eq!(field_of(&t.payload().unwrap(), "description")["value"], "Short lines here");
    t.say("clear the description");
    let after = field_of(&t.payload().unwrap(), "description");
    assert_eq!(after["own"], false);
    assert!(after["value"].as_str().unwrap().starts_with("Closes youtube.com"), "{after}");

    // Instant does not write one: it says so and the plain one stays.
    let said = t.say("write a description for Video");
    assert!(!said.is_empty());
    assert_eq!(shown(&mut t, "rule-002").1, false);
}

/// AC-007: "A longer one is not saved and the user is told the limit."
#[test]
fn a_description_over_200_characters_is_refused_with_the_limit() {
    let mut t = Thread::with(rules());
    let exact = "y".repeat(200);
    t.say(&format!("describe Video as {exact}"));
    assert_eq!(shown(&mut t, "rule-002"), (exact.clone(), true), "200 characters fit");

    let reply = t.say(&format!("describe Video as {}", "z".repeat(201)));
    assert!(reply.contains("200 characters"), "{reply}");
    assert_eq!(shown(&mut t, "rule-002").0, exact, "nothing was saved");
    assert!(description_file::save(&t.rules, "rule-002", START_AT, &"z".repeat(201)).is_err());
}

const START_AT: &str = crate::START;

fn video(t: &Thread) -> Rule {
    t.saved().into_iter().find(|r| r.id == "rule-002").unwrap()
}

/// Review 1: Undo after a description change brings back the words that were there before, and
/// only those, also when an older change is still held.
#[test]
fn undo_after_a_description_change_brings_back_the_earlier_words_and_nothing_else() {
    let mut t = Thread::with(rules());
    t.say("turn off Video");
    assert!(!video(&t).enabled);
    t.say("describe Video as First words");
    t.say("describe Video as Second words");
    let said = t.say("undo");
    assert!(!said.contains("nothing to undo"), "{said}");
    assert_eq!(shown(&mut t, "rule-002"), ("First words".to_string(), true));
    assert!(!video(&t).enabled, "the older change was not undone");
    t.say("undo");
    assert_eq!(shown(&mut t, "rule-002"), ("First words".to_string(), true), "nothing more to take back");

    // With no words before, undo brings the plain description back.
    let mut u = Thread::with(rules());
    u.say("describe Video as Only words");
    u.say("undo");
    let (words, own) = shown(&mut u, "rule-002");
    assert!(!own && words.starts_with("Closes youtube.com"), "{words}");

    // A save of a description with another field is one step.
    let mut s = Thread::with(rules());
    let penalty = video(&s).penalty;
    s.pick(&line("rules_table", "edit:rule-002")).expect("edit opens");
    s.pick(&line("rule_form", "set:penalty:force_minimize_penalty")).expect("a pick stages");
    s.ctx.dialog.frame.edit.as_mut().unwrap().staged.push(("description".to_string(), "Staged words".to_string()));
    s.pick(&line("edit_card", "save_changes")).expect("save runs");
    assert_eq!((shown(&mut s, "rule-002"), video(&s).penalty == penalty), (("Staged words".to_string(), true), false));
    s.say("undo");
    assert_eq!((shown(&mut s, "rule-002").1, video(&s).penalty == penalty), (false, true), "both come back in one undo");
}

/// Review 5 and 6: only a change sentence sets a description, and a rule name with a cue in it is whole.
#[test]
fn only_a_change_sentence_sets_a_description_and_a_name_with_to_in_it_stays_whole() {
    let mut t = Thread::with(rules());
    t.say("block job description sites on Video from 9 to 5");
    assert!(!description_file::path_for(&t.rules).exists(), "that sentence is not about a description");

    let mut all = rules();
    all.push(site_rule("rule-003", "Back to school", &["khanacademy.org"], Seal::NoSeal));
    let mut u = Thread::with(all);
    u.say("set the description of Back to school to Keeps me on track");
    assert_eq!(shown(&mut u, "rule-003"), ("Keeps me on track".to_string(), true));
    u.say("describe Back to school as Homework first");
    assert_eq!(shown(&mut u, "rule-003"), ("Homework first".to_string(), true));
}

/// Review 7: with the Description field picked, the card's own words still save and cancel.
#[test]
fn with_the_description_field_picked_save_changes_and_cancel_still_work() {
    let mut t = Thread::with(rules());
    let penalty = video(&t).penalty;
    let open_field = |t: &mut Thread| {
        t.pick(&line("rules_table", "edit:rule-002")).expect("edit opens");
        t.ctx.dialog.frame.edit.as_mut().unwrap().field = Some("description".to_string());
        t.ctx.dialog.frame.open = None;
    };
    open_field(&mut t);
    t.pick(&line("rule_form", "set:penalty:force_minimize_penalty")).expect("a pick stages");
    t.say("save changes");
    assert!(video(&t).penalty != penalty, "it saved the staged change");
    assert_eq!(shown(&mut t, "rule-002").1, false, "and did not become the description");

    open_field(&mut t);
    t.say("cancel");
    assert!(t.ctx.dialog.frame.edit.is_none(), "cancel left edit mode");
    assert_eq!(shown(&mut t, "rule-002").1, false);
    assert!(!description_file::path_for(&t.rules).exists());
}

/// AC-010: "A new rule never shows the description of a deleted one, and undoing a delete brings it back."
#[test]
fn a_new_rule_never_inherits_and_an_undone_delete_restores() {
    let mut t = Thread::with(rules());
    t.say("describe Video as Keeps me off video at work");
    t.pick(&line("rules_table", "delete:rule-002")).expect("delete asks");
    t.pick(&line("confirm_delete", "yes")).expect("delete runs");
    assert_eq!(t.saved().len(), 1);
    t.pick(&line("outcome_delete", "undo_delete")).expect("undo runs");
    assert_eq!(shown(&mut t, "rule-002"), ("Keeps me off video at work".to_string(), true), "undo brings it back");

    // The same id made again later is a new rule and starts plain.
    t.pick(&line("rules_table", "delete:rule-002")).expect("delete asks");
    t.pick(&line("confirm_delete", "yes")).expect("delete runs");
    let mut again = site_rule("rule-002", "Games", &["steam.com"], Seal::NoSeal);
    again.created_at = "2026-12-11T09:00:00Z".to_string();
    let mut all = t.saved();
    all.push(again);
    crate::save_rules(&t.rules, all);
    let (words, own) = shown(&mut t, "rule-002");
    assert!(!own && words.starts_with("Closes steam.com"), "{words}");

    // A rename keeps the description.
    let mut r = Thread::with(rules());
    r.say("describe Video as Keeps me off video at work");
    r.say("rename Video to Clips");
    assert_eq!(shown(&mut r, "rule-002"), ("Keeps me off video at work".to_string(), true));
}
