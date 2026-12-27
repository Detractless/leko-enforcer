use leko_core::models::{Penalty, Seal};
use leko_core::TechnologyManagementRule as Rule;
use serde_json::Value;

use crate::{save_rules, site_rule, Thread};

fn line(node: &str, id: &str) -> String {
    format!(r#"{{"action":"footer_pick","node":"{node}","id":"{id}"}}"#)
}

fn three() -> Vec<Rule> {
    vec![
        site_rule("rule-001", "News", &["news.com"], Seal::NoSeal),
        site_rule("rule-002", "Video", &["youtube.com"], Seal::NoSeal),
        site_rule("rule-003", "Social", &["x.com"], Seal::NoSeal),
    ]
}

fn pick(t: &mut Thread, node: &str, id: &str) {
    assert!(t.pick(&line(node, id)).is_some(), "{node} {id} ran");
}

/// Opens the edit card of `rule_id` the way the Rules Table does.
fn open_edit(t: &mut Thread, rule_id: &str) {
    pick(t, "rules_table", &format!("edit:{rule_id}"));
    assert_eq!(t.node(), "edit_card");
}

/// AC-006: "Staged changes save once with one undo step."
#[test]
fn staged_changes_save_once_with_one_undo_step() {
    let mut t = Thread::with(three());
    open_edit(&mut t, "rule-001");
    let form = t.payload().unwrap()["rule_form"].clone();
    assert_eq!(form["editing"], true);
    let fields = form["fields"].as_array().unwrap();
    let penalty = fields.iter().find(|f| f["field"] == "penalty").expect("a penalty field");
    assert_eq!(penalty["locked"], false);
    assert!(penalty["choices"].as_array().unwrap().len() >= 2, "{penalty}");
    assert!(fields.iter().all(|f| f["locked"].is_boolean()), "every field carries locked");

    // A pick stages in place: silent, with the count, and nothing is written.
    let before = t.saved();
    let res = t.pick(&line("rule_form", "set:penalty:force_minimize_penalty")).expect("the pick runs");
    assert!(res.speech.is_none(), "{:?}", res.speech);
    let held = t.payload().unwrap();
    assert_eq!((held["in_place"].clone(), held["rule_form"]["staged"].clone()), (Value::Bool(true), Value::from(1)));
    pick(&mut t, "rule_form", "set:enabled:off");
    assert_eq!(t.payload().unwrap()["rule_form"]["staged"], 2);
    assert_eq!(t.saved(), before, "staging writes nothing");

    // Save Changes writes everything in one save with one undo step.
    pick(&mut t, "edit_card", "save_changes");
    let now = t.saved();
    assert!(!now[0].enabled && now[0].penalty == Some(Penalty::ForceMinimize), "{:?}", now[0]);
    assert_eq!(now[1..], before[1..], "no other rule moved");
    assert_eq!(t.node(), "outcome_edit");
    let outcome = t.payload().unwrap()["outcome"].clone();
    assert_eq!(outcome["icon"], "check");
    assert!(outcome["text"].as_str().unwrap().starts_with("Updated News: "), "{outcome}");
    pick(&mut t, "outcome_edit", "undo_edit");
    assert_eq!(t.saved(), before, "one undo restores both changes");

    // Cancel writes nothing.
    let mut c = Thread::with(three());
    open_edit(&mut c, "rule-001");
    pick(&mut c, "rule_form", "set:enabled:off");
    pick(&mut c, "edit_card", "cancel_edit");
    assert_eq!(c.saved(), three());
    assert!(c.payload().unwrap()["outcome"]["text"].as_str().unwrap().starts_with("Cancelled "), "{:?}", c.payload());

    // A seal that starts between staging and save refuses, names the field and writes nothing.
    let mut s = Thread::with(three());
    open_edit(&mut s, "rule-001");
    pick(&mut s, "rule_form", "set:enabled:off");
    let mut locked = three();
    locked[0].seal = Seal::CountdownSeal { wait_seconds: 3600, unseal_requested_at: None };
    save_rules(&s.rules, locked.clone());
    let reply = s.pick(&line("edit_card", "save_changes")).expect("the pick runs").speech.unwrap_or_default();
    assert!(reply.contains("enabled") && reply.contains("News"), "{reply}");
    assert_eq!(s.saved(), locked, "nothing was written");

    // A field the seal blocks from loosening opens locked.
    let mut l = Thread::with(locked);
    open_edit(&mut l, "rule-001");
    let fields = l.payload().unwrap()["rule_form"]["fields"].clone();
    let status = fields.as_array().unwrap().iter().find(|f| f["field"] == "enabled").unwrap().clone();
    assert_eq!(status["locked"], true, "{status}");
}

/// Deleting several rules and sealing one ask with a card. Its two buttons are the question's own
/// yes and no, so the card can answer it, and a typed "yes" still works.
#[test]
fn delete_several_and_seal_questions_carry_a_card_whose_buttons_answer_them() {
    let mut t = Thread::with(three());
    let reply = t.say("Delete all rules");
    assert!(reply.starts_with("Delete every rule without a seal? News") && reply.ends_with("Social will be open again right away."), "{reply}");
    let card = t.payload().unwrap();
    let confirm = &card["delete_confirm"];
    assert_eq!((confirm["node"].as_str(), confirm["more"].as_u64()), (Some("confirm_delete_all"), Some(0)));
    let rows = confirm["rules"].as_array().unwrap();
    assert_eq!(rows.iter().map(|r| r["name"].as_str().unwrap()).collect::<Vec<_>>(), ["News", "Video", "Social"]);
    assert!(rows.iter().all(|r| r["target"].is_string() && r["schedule"].is_string()), "{confirm}");
    assert_eq!(card["settle"]["text"], "Asked to confirm deleting 3 rules.");
    assert_eq!(t.options(), ["yes", "no"], "the card's two buttons are the question's answers");
    pick(&mut t, "confirm_delete_all", "no");
    assert_eq!(t.saved(), three(), "Cancel deletes nothing");
    t.say("Delete all rules");
    pick(&mut t, "confirm_delete_all", "yes");
    assert!(t.saved().is_empty(), "Delete removes all three");

    // Six rules: four lines and a count, and the question gives the count instead of six names.
    let six: Vec<Rule> = (1..=6).map(|n| site_rule(&format!("rule-00{n}"), &format!("Rule {n}"), &[format!("site{n}.com").as_str()], Seal::NoSeal)).collect();
    let mut many = Thread::with(six);
    assert_eq!(many.say("Delete all rules"), "Delete every rule without a seal? These 6 rules will be open again right away.");
    let confirm = many.payload().unwrap()["delete_confirm"].clone();
    assert_eq!((confirm["rules"].as_array().unwrap().len(), confirm["more"].as_u64()), (4, Some(2)));
    assert_eq!(many.payload().unwrap()["settle"]["text"], "Asked to confirm deleting 6 rules.");
    many.say("yes");
    assert!(many.saved().is_empty(), "a typed yes still deletes all six");

    // A few picked rules: the same card, answering its own question.
    let mut few = Thread::with(three());
    few.say("What rules do I have?");
    assert_eq!(few.say("Delete the first two"), "Delete News and Video?");
    assert_eq!(few.payload().unwrap()["delete_confirm"]["node"], "confirm_delete_picked");
    pick(&mut few, "confirm_delete_picked", "yes");
    assert_eq!(few.saved(), three()[2..]);

    // Sealing a rule with no end time: the countdown card.
    let mut s = Thread::with(three());
    s.say("Seal the News rule");
    assert_eq!(s.node(), "confirm_seal_countdown");
    let seal = s.payload().unwrap()["seal_confirm"].clone();
    assert_eq!((seal["node"].as_str(), seal["name"].as_str(), seal["seal"].as_str()), (Some("confirm_seal_countdown"), Some("News"), Some("10 minute countdown")));
    assert!(seal["target"].as_str().is_some_and(|words| !words.is_empty()), "{seal}");
    assert_eq!(s.payload().unwrap()["settle"]["text"], "Asked to confirm sealing News.");
    pick(&mut s, "confirm_seal_countdown", "no");
    assert_eq!(s.saved(), three(), "Cancel seals nothing");
    s.say("Seal the News rule");
    pick(&mut s, "confirm_seal_countdown", "yes");
    assert!(matches!(s.saved()[0].seal, Seal::CountdownSeal { .. }), "{:?}", s.saved()[0].seal);

    // A rule with an end time is sealed until then.
    let mut u = Thread::open();
    u.say("Block reddit for 1 hour");
    u.say("Seal it");
    assert_eq!(u.node(), "confirm_seal_until");
    let seal = u.payload().unwrap()["seal_confirm"].clone();
    assert_eq!(seal["node"], "confirm_seal_until");
    assert!(seal["seal"].as_str().unwrap().starts_with("Until "), "{seal}");
    pick(&mut u, "confirm_seal_until", "yes");
    assert!(matches!(u.saved()[0].seal, Seal::ActiveScheduleSeal { .. }), "{:?}", u.saved()[0].seal);
}

/// AC-007: "The undo chips restore the last edit or delete exactly."
#[test]
fn undo_chips_restore_the_last_edit_or_delete_exactly() {
    // Delete: the confirmation payload and yes/no stay, then Removed, then Undo Delete.
    let mut t = Thread::with(three());
    pick(&mut t, "rules_table", "delete:rule-002");
    let confirm = t.payload().unwrap()["delete_confirm"].clone();
    assert_eq!(confirm["name"], "Video");
    assert!(!confirm["target"].is_null() && !confirm["schedule"].is_null(), "{confirm}");
    assert_eq!(t.node(), "confirm_delete");
    assert_eq!(t.options(), ["yes", "no"]);
    pick(&mut t, "confirm_delete", "yes");
    assert_eq!(t.saved().len(), 2);
    let outcome = t.payload().unwrap()["outcome"].clone();
    assert_eq!((outcome["icon"].as_str(), outcome["text"].as_str()), (Some("trash"), Some("Removed Video.")));
    assert_eq!(t.labels(), ["Undo Delete", "Show Rules"]);
    pick(&mut t, "outcome_delete", "undo_delete");
    assert_eq!(t.saved(), three(), "the rule is back with its old id at its old place");
    assert_eq!(t.payload().unwrap()["outcome"]["icon"], "check");

    // Edit: Undo Edit restores the rule exactly.
    let mut e = Thread::with(three());
    open_edit(&mut e, "rule-001");
    pick(&mut e, "rule_form", "set:penalty:force_minimize_penalty");
    pick(&mut e, "edit_card", "save_changes");
    assert_eq!(e.labels(), ["Undo Edit", "Show Rules"]);
    pick(&mut e, "outcome_edit", "undo_edit");
    assert_eq!(e.saved(), three());

    // Undo after a newer change undoes only the newest change.
    let mut n = Thread::with(three());
    open_edit(&mut n, "rule-001");
    pick(&mut n, "rule_form", "set:penalty:force_minimize_penalty");
    pick(&mut n, "edit_card", "save_changes");
    open_edit(&mut n, "rule-003");
    pick(&mut n, "rule_form", "set:enabled:off");
    pick(&mut n, "edit_card", "save_changes");
    pick(&mut n, "outcome_edit", "undo_edit");
    let rules = n.saved();
    assert!(rules[2].enabled, "the newest change is undone");
    assert_eq!(rules[0].penalty, Some(Penalty::ForceMinimize), "the older change stays");

    // A rule that was just made offers a plain Undo with Show Rules.
    let mut m = Thread::open();
    m.say("Block reddit for 1 hour");
    assert_eq!(m.labels(), ["Add Seal", "Add Pass", "Undo", "Show Rules"]);
    assert_eq!(m.payload().unwrap()["outcome"]["icon"], "plus");
    assert!(m.payload().unwrap()["outcome"]["text"].as_str().unwrap().starts_with("Created "), "{:?}", m.payload());
    pick(&mut m, "rule_applied", "undo");
    assert!(m.saved().is_empty());
}
