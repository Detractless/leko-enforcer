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

/// A toggle click is quiet: it leaves the speech running and sends no thinking bubble (that would
/// file the list away). Its silent reply sends only the fresh list, no idle that would end the
/// speech animation; any other silent turn sends only idle.
#[test]
fn a_landed_toggle_sends_the_list_back_without_a_bubble() {
    use leko_voice::conversation::footer::turn::quiet_pick;
    use leko_voice::conversation::pill_actions::silent_reply_for;
    let in_place = |id: &str| quiet_pick(&line("rules_table", id));
    assert!(in_place("toggle:rule-001"));
    assert!(!in_place("edit:rule-001") && !in_place("delete:rule-001"), "other row picks stop the speech and keep their bubble");
    assert!(quiet_pick(&line("usage_card", "scope:apps")) && !quiet_pick("not a footer line"));

    let mut t = Thread::with(vec![site_rule("rule-001", "News", &["news.com"], Seal::NoSeal), site_rule("rule-002", "Video", &["youtube.com"], sealed())]);
    t.say("What rules do I have?");
    let sent = |held: Option<Value>| {
        let mut out = Vec::new();
        silent_reply_for(held.as_ref(), &mut |e| out.push(e["type"].as_str().unwrap_or("").to_string() + ":" + e["state"].as_str().unwrap_or("")));
        out
    };
    t.pick(&line("rules_table", "toggle:rule-001")).expect("the pick runs");
    assert_eq!(sent(t.payload()), ["reply_card:"], "only the fresh list goes back");
    assert_eq!(sent(None), ["state:idle"]);
}

/// A rule row reads plainly: an unset pass, seal or penalty is "N/A", the penalty shows once, and
/// a one-time span is a short local date and clock time, not two raw timestamps.
#[test]
fn a_rule_row_reads_plainly() {
    use leko_voice::dialog::rule_form::payload::span_in;
    let mut t = two_rules();
    t.say("What rules do I have?");
    let row = t.payload().expect("a Rules Table")["rules_table"]["rows"][0].clone();
    assert_eq!((row["pass"].as_str(), row["seal"].as_str()), (Some("N/A"), Some("N/A")), "{row}");
    assert!(row.get("modifier").is_none(), "the penalty is not sent twice: {row}");

    let utc = chrono::Utc;
    let same_day = span_in("2026-12-15T18:52:30.282501+00:00", "2026-12-15T19:22:30.282501+00:00", &utc);
    assert_eq!(same_day.as_deref(), Some("Dec 15, 6:52 PM to 7:22 PM"));
    let over_midnight = span_in("2026-12-15T23:52:30+00:00", "2026-12-16T00:22:30+00:00", &utc);
    assert_eq!(over_midnight.as_deref(), Some("Dec 15, 11:52 PM to Dec 16, 12:22 AM"));
    assert_eq!(span_in("soon", "later", &utc), None, "a bad time falls back to the raw text");

    // A saved app shows by the name the app list found, an unknown id as itself.
    use leko_voice::app_catalog::{app_list, InstalledApp};
    let store = InstalledApp { name: "App Store".into(), file_name: "App Store".into(), bundle_id: "com.apple.AppStore".into(), path: "/System/Applications/App Store.app".into(), running: false };
    app_list::finish(vec![store]);
    let apps = leko_core::models::Target::SpecificApps { apps: vec!["com.apple.AppStore".into(), "com.example.gone".into()] };
    assert_eq!(leko_voice::dialog::rule_form::payload::target_words(&apps), "Specific Apps: App Store, com.example.gone");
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
