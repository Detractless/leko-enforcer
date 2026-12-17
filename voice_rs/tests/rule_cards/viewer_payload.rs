use leko_core::models::Seal;
use serde_json::Value;

use crate::{site_rule, Thread};

fn line(node: &str, id: &str) -> String {
    format!(r#"{{"action":"footer_pick","node":"{node}","id":"{id}"}}"#)
}

fn two_rules() -> Thread {
    Thread::with(vec![site_rule("rule-001", "News", &["news.com"], Seal::NoSeal), site_rule("rule-002", "Video", &["youtube.com"], Seal::NoSeal)])
}

fn sealed() -> Seal {
    Seal::CountdownSeal { wait_seconds: 3600, unseal_requested_at: None }
}

fn spoken(t: &Thread) -> usize {
    t.said.lock().unwrap().len()
}

/// AC-005: "A toggle reply is in place, silent and stays gated."
#[test]
fn toggle_reply_is_in_place_silent_and_stays_gated() {
    let mut t = Thread::with(vec![site_rule("rule-001", "News", &["news.com"], Seal::NoSeal), site_rule("rule-002", "Video", &["youtube.com"], sealed())]);
    t.say("What rules do I have?");
    let table = t.payload().expect("a Rules Table")["rules_table"].clone();
    assert_eq!((table["on"].as_u64(), table["off"].as_u64()), (Some(2), Some(0)));
    let row = &table["rows"][0];
    for key in ["name", "target", "schedule", "penalty", "seal", "pass", "enabled", "sealed", "actions"] {
        assert!(!row[key].is_null(), "{key} in {row}");
    }
    assert_eq!(row["sealed"], false);
    let actions = |row: &Value| row["actions"].as_array().unwrap().iter().filter_map(|a| a.as_str()).collect::<Vec<_>>().join(",");
    assert_eq!(actions(&table["rows"][0]), "edit,rename,toggle,delete");
    assert_eq!(table["rows"][1]["sealed"], true);
    assert!(!actions(&table["rows"][1]).contains("toggle") && !actions(&table["rows"][1]).contains("delete"), "{}", table["rows"][1]);

    // An allowed toggle: in place, nothing spoken, the open question and timer untouched.
    let said = spoken(&t);
    let turns = t.ctx.dialog.history.turns().count();
    let res = t.pick(&line("rules_table", "toggle:rule-001")).expect("the pick runs");
    assert!(res.speech.is_none(), "{:?}", res.speech);
    assert_eq!(spoken(&t), said, "nothing was spoken");
    assert_eq!(t.ctx.dialog.history.turns().count(), turns, "no new turn");
    let after = t.payload().expect("a payload");
    assert_eq!(after["in_place"], true);
    assert_eq!(after["rules_table"]["off"], 1);
    assert_eq!(after["rules_table"]["rows"][0]["enabled"], false);
    assert!(!actions(&after["rules_table"]["rows"][1]).contains("toggle"), "the sealed row stays gated");
    assert!(!t.saved()[0].enabled);

    // A toggle the seal refuses is a spoken new turn that explains the lock.
    let res = t.pick(&line("rules_table", "toggle:rule-002")).expect("the pick runs");
    let reply = res.speech.expect("a spoken reply");
    assert!(!reply.is_empty());
    assert!(t.saved()[1].enabled, "the sealed rule stays on");
    let after = t.payload();
    assert!(after.as_ref().map_or(true, |p| p["in_place"] != true), "{after:?}");

    // A Wave 1 rules file lists the same rows without any new field being required.
    let mut old = two_rules();
    old.say("What rules do I have?");
    assert_eq!(old.payload().unwrap()["rules_table"]["rows"].as_array().unwrap().len(), 2);
}

/// A landed toggle opens no question bubble (that would file the list away) and its silent reply
/// still sends the fresh list to the pill before idle; a refused one sends only idle.
#[test]
fn a_landed_toggle_sends_the_list_back_without_a_bubble() {
    use leko_voice::conversation::footer::line::parse;
    use leko_voice::conversation::pill_actions::silent_reply_for;
    use leko_voice::conversation::rule_footer::rule_action::answers_in_place;
    let in_place = |id: &str| answers_in_place(&parse(&line("rules_table", id)).unwrap());
    assert!(in_place("toggle:rule-001"));
    assert!(!in_place("edit:rule-001") && !in_place("delete:rule-001"), "other row picks keep their bubble");
    assert!(answers_in_place(&parse(&line("usage_card", "view:week")).unwrap()));

    let mut t = Thread::with(vec![site_rule("rule-001", "News", &["news.com"], Seal::NoSeal), site_rule("rule-002", "Video", &["youtube.com"], sealed())]);
    t.say("What rules do I have?");
    let sent = |held: Option<Value>| {
        let mut out = Vec::new();
        silent_reply_for(held.as_ref(), &mut |e| out.push(e["type"].as_str().unwrap_or("").to_string() + ":" + e["state"].as_str().unwrap_or("")));
        out
    };
    t.pick(&line("rules_table", "toggle:rule-001")).expect("the pick runs");
    assert_eq!(sent(t.payload()), ["reply_card:", "state:idle"], "the fresh list goes back before idle");
    assert_eq!(sent(None), ["state:idle"]);
}

fn settle_of(t: &Thread) -> (String, String) {
    let payload = t.payload().expect("a payload");
    let settle = &payload["settle"];
    (settle["icon"].as_str().unwrap_or("").to_string(), settle["text"].as_str().unwrap_or("").to_string())
}

fn no_dash(value: &Value) {
    let text = value.to_string();
    assert!(!text.contains('\u{2014}') && !text.contains('\u{2013}'), "a dash in {text}");
}

/// AC-009: "Every card payload has a settle summary and no dash."
#[test]
fn every_card_payload_has_a_settle_summary_and_no_dash() {
    let mut t = two_rules();
    t.say("What rules do I have?");
    assert_eq!(settle_of(&t), ("list".into(), "Showed 2 rules.".into()));
    no_dash(&t.payload().unwrap());

    t.pick(&line("rules_table", "edit:rule-001")).expect("the pick runs");
    assert_eq!(settle_of(&t), ("edit".into(), "Opened News for editing.".into()));
    no_dash(&t.payload().unwrap());

    let mut d = two_rules();
    d.pick(&line("rules_table", "delete:rule-001")).expect("the pick runs");
    assert_eq!(settle_of(&d), ("trash".into(), "Asked to confirm deleting News.".into()));
    let footer = d.footer();
    let primary: Vec<&str> = footer["options"].as_array().unwrap().iter().filter(|o| o["primary"] == true).filter_map(|o| o["label"].as_str()).collect();
    assert_eq!(primary, ["Delete News"], "{footer}");
    no_dash(&d.payload().unwrap());

    let mut a = Thread::open();
    a.install(&[("Xcode", "com.apple.dt.Xcode")]);
    a.walk(&["make a rule", "apps", "specific apps"]);
    let (icon, text) = settle_of(&a);
    assert_eq!((icon.as_str(), text.as_str()), ("apps", "Showed 1 apps."));
    no_dash(&a.payload().unwrap());

    let mut w = Thread::open();
    w.walk(&["make a rule", "websites", "specific websites"]);
    let (icon, text) = settle_of(&w);
    assert_eq!(icon, "apps");
    assert!(text.starts_with("Showed ") && text.ends_with(" websites."), "{text}");
    no_dash(&w.payload().unwrap());
}
