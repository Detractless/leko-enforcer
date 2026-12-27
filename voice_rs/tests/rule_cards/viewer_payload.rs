use leko_core::models::{Seal, TimeBasedSchedule, Window};
use leko_voice::conversation::time_style::{pretend, TimeStyle};
use leko_voice::dialog::rule_form::payload::span_in;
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
    assert_eq!(leko_voice::dialog::rule_form::payload::target_words(&apps), "App Store +1");
}

fn weekly(id: &str, days: &[u32], from: u32, to: u32) -> leko_core::TechnologyManagementRule {
    let mut rule = site_rule(id, "Weekly", &["news.com"], Seal::NoSeal);
    rule.schedule.time_based = TimeBasedSchedule::RoutineSchedule { days: days.to_vec(), windows: vec![Window { start_minute: from, end_minute: to }] };
    rule
}

/// The schedule words of each row of the rules table.
fn schedules(rules: Vec<leko_core::TechnologyManagementRule>) -> Vec<String> {
    let mut t = Thread::with(rules);
    t.say("What rules do I have?");
    let rows = t.payload().expect("a Rules Table")["rules_table"]["rows"].clone();
    rows.as_array().unwrap().iter().map(|row| row["schedule"].as_str().unwrap().to_string()).collect()
}

/// AC-001: days read as names on the table, the edit card and in what a model is told.
#[test]
fn days_read_as_names_on_every_card() {
    let _style = pretend(TimeStyle::Hour24, false);
    let rules = vec![weekly("rule-001", &[1, 2, 3, 4, 5], 540, 1020), weekly("rule-002", &[6, 7], 540, 1020), weekly("rule-003", &[1, 2, 3, 4, 5, 6, 7], 540, 1020), weekly("rule-004", &[5, 1, 3], 540, 1020)];
    assert_eq!(schedules(rules.clone()), ["Weekdays, 09:00 to 17:00", "Weekends, 09:00 to 17:00", "Every day, 09:00 to 17:00", "Mon, Wed, Fri, 09:00 to 17:00"]);
    let mut t = Thread::with(rules.clone());
    t.pick(&line("rules_table", "edit:rule-004")).expect("the pick runs");
    let form = t.payload().expect("the edit card")["rule_form"]["fields"].to_string();
    assert!(form.contains("Mon, Wed, Fri, 09:00 to 17:00") && !form.contains("days 1"), "{form}");
    let now = crate::start_now();
    let told = leko_voice::harness::rule_lines::lines(&leko_voice::dialog::setup::snapshot(&t.rules, &t.ctx.apps, &now), &now);
    assert_eq!(told[3]["schedule"], "Mon, Wed, Fri, 09:00 to 17:00");
    assert!(told[0]["schedule"].as_str().unwrap().starts_with("Weekdays, 09:00 to 17:00"), "{}", told[0]);
}

/// AC-002: one style for a weekly rule, a one-time rule, a spoken time and a model's text, also past midnight.
#[test]
fn one_time_style_holds_for_weekly_and_one_time_rules() {
    use leko_voice::dialog::spec::spec_wording::clock_words::clock_with_day;
    let utc = chrono::Utc;
    let one_time = || span_in("2026-12-15T17:00:00+00:00", "2026-12-15T18:30:00+00:00", &utc).unwrap();
    let night = || schedules(vec![weekly("rule-001", &[1, 2, 3], 22 * 60, 6 * 60)]).remove(0);
    let at = chrono::DateTime::parse_from_rfc3339("2026-12-10T17:00:00+00:00").unwrap().with_timezone(&chrono::Utc);
    let told = || {
        let mut t = Thread::with(vec![weekly("rule-001", &[1], 12 * 60, 0)]);
        t.say("hello");
        let now = crate::start_now();
        leko_voice::harness::rule_lines::lines(&leko_voice::dialog::setup::snapshot(&t.rules, &t.ctx.apps, &now), &now)[0]["schedule"].to_string()
    };
    {
        let _style = pretend(TimeStyle::Hour12, true);
        assert_eq!(one_time(), "Dec 15, 5:00 PM to 6:30 PM");
        assert_eq!(night(), "Mon, Tue, Wed, 10:00 PM to 6:00 AM");
        assert_eq!(clock_with_day(at, &crate::start_now()), "5:00 PM");
        assert_eq!(told(), "\"Mon, 12:00 PM to 12:00 AM\"", "a model reads the chosen style: noon and midnight are said as such");
    }
    {
        let _style = pretend(TimeStyle::Hour24, false);
        assert_eq!(one_time(), "Dec 15, 17:00 to 18:30");
        assert_eq!(night(), "Mon, Tue, Wed, 22:00 to 06:00");
        assert_eq!(clock_with_day(at, &crate::start_now()), "17:00");
        assert_eq!(told(), "\"Mon, 12:00 to 00:00\"");
    }
    let _style = pretend(TimeStyle::SameAsMac, true);
    assert_eq!(night(), "Mon, Tue, Wed, 22:00 to 06:00", "Same as my Mac follows the Mac");
}

fn sites_rule(count: usize) -> leko_core::TechnologyManagementRule {
    let names: Vec<String> = (0..count).map(|n| if n == 0 { "youtube.com".to_string() } else { format!("site{n}.com") }).collect();
    site_rule("rule-001", "Video", &names.iter().map(String::as_str).collect::<Vec<_>>(), Seal::NoSeal)
}

/// AC-006: the first name and a count; one name alone; two names read "+1"; websites and apps together.
#[test]
fn many_targets_read_as_the_first_and_a_count() {
    let target_of = |count: usize| {
        let mut t = Thread::with(vec![sites_rule(count)]);
        t.say("What rules do I have?");
        t.payload().expect("a Rules Table")["rules_table"]["rows"][0].clone()
    };
    let many = target_of(21);
    assert_eq!(many["target"], "youtube.com +20");
    assert_eq!((many["targets"].as_array().unwrap().len(), many["noun"].as_str()), (21, Some("websites")));
    assert_eq!(target_of(2)["target"], "youtube.com +1");
    let one = target_of(1);
    assert_eq!((one["target"].as_str(), one["targets"].as_array().unwrap().len()), (Some("youtube.com"), 1));
    let mut t = Thread::with(vec![sites_rule(21)]);
    t.pick(&line("rules_table", "edit:rule-001")).expect("the pick runs");
    let field = t.payload().expect("the edit card")["rule_form"]["fields"][1].clone();
    assert_eq!((field["value"].as_str(), field["targets"].as_array().map(Vec::len)), (Some("youtube.com +20"), Some(21)));
    // A rule for websites and apps counts them together and calls them targets.
    let mut draft = leko_voice::dialog::rule_draft::RuleDraft::default();
    draft.sites = vec!["a.com".into(), "b.com".into()];
    draft.apps = vec![leko_voice::app_catalog::InstalledApp { name: "Steam".into(), file_name: "Steam".into(), bundle_id: "com.valve.steam".into(), path: "/Applications/Steam.app".into(), running: false }];
    let form = leko_voice::dialog::rule_form::payload::draft_form(&draft, "pick_site").expect("a form");
    let target = &form["rule_form"]["fields"][1];
    assert_eq!((target["value"].as_str(), target["noun"].as_str(), target["targets"].as_array().map(Vec::len)), (Some("Steam +2"), Some("targets"), Some(3)));
    // The answered step of the guided setup carries the names too, so its count opens the list.
    let done = |node: &str| leko_voice::dialog::rule_form::card_payloads::draft_card(&draft, node, &t.rules).expect("a card")["rule_form"]["done"].clone();
    let step = done("ask_schedule")[0].clone();
    assert_eq!((step["field"].as_str(), step["value"].as_str(), step["noun"].as_str()), (Some("target"), Some("Steam +2"), Some("targets")));
    assert_eq!((step["targets"].as_array().map(Vec::len), step.get("chosen")), (Some(3), None));
    for step in done("review_rule").as_array().unwrap().iter().skip(1) {
        let keys: Vec<&str> = step.as_object().unwrap().keys().map(String::as_str).collect();
        assert_eq!(keys, ["field", "label", "value"], "the other steps stay as they were");
    }
}

/// AC-008: the spoken question names the first and a count, the card and a model keep every name.
#[test]
fn the_delete_question_is_short_and_a_model_gets_every_name() {
    let mut t = Thread::with(vec![sites_rule(21)]);
    let said = t.pick(&line("rules_table", "delete:rule-001")).expect("the pick runs").speech.expect("a spoken question");
    assert!(said.contains("YouTube +20") && !said.contains("site5.com"), "{said}");
    assert_eq!(t.payload().expect("the delete card")["delete_confirm"]["targets"].as_array().map(Vec::len), Some(21));
    let now = crate::start_now();
    let told = leko_voice::harness::rule_lines::lines(&leko_voice::dialog::setup::snapshot(&t.rules, &t.ctx.apps, &now), &now);
    let target = told[0]["target"].as_str().unwrap();
    assert!(target.contains("site5.com") && target.contains("site20.com") && !target.contains('+'), "{target}");
    let mut one = Thread::with(vec![sites_rule(1)]);
    let said = one.pick(&line("rules_table", "delete:rule-001")).unwrap().speech.unwrap();
    assert!(said.contains("YouTube") && !said.contains('+'), "{said}");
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
    assert_eq!((icon.as_str(), text.as_str()), ("apps", "Showed 1 app to pick from."), "the picker says what it listed");
    let mut one = Thread::with(vec![sites_rule(1)]);
    one.say("What rules do I have?");
    assert_eq!(settle_of(&one), ("list".into(), "Showed 1 rule.".into()), "one rule is not \"1 rules\"");
    no_dash(&a.payload().unwrap());

    let mut w = Thread::open();
    w.walk(&["make a rule", "websites", "specific websites"]);
    let (icon, text) = settle_of(&w);
    assert!(icon == "apps" && text.starts_with("Showed ") && text.ends_with(" websites to pick from."), "{icon} {text}");
    no_dash(&w.payload().unwrap());
}
