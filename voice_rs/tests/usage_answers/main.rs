//! usage-qa-and-card: the spent, top and left answers, the usage card payload and its plain
//! states. Every thread runs on a scripted clock; a router that counts its calls proves that no
//! answer reached the Teacher.

mod fixtures;
mod full_list_tests;
mod site_recording_tests;

use fixtures::{plain_rule, separate_limit, session_limit, time_limit, week_of_use, Thread};
use serde_json::Value;

/// AC-001: "spent answers come from the day files with no Teacher call".
#[test]
fn spent_answers_come_from_the_day_files_with_no_teacher_call() {
    let mut t = Thread::open();
    week_of_use(&t);
    assert_eq!(t.say("How much time did I spend on YouTube today?"), "You spent 1 hour and 12 minutes on youtube.com today.");
    assert_eq!(t.say("how much time did i spend on youtube dot com today"), "You spent 1 hour and 12 minutes on youtube.com today.");
    assert_eq!(t.say("How much time did I spend on youtube.com yesterday?"), "You spent 30 minutes on youtube.com yesterday.");
    assert_eq!(t.say("How much time did I spend on YouTube this week?"), "You spent 1 hour and 42 minutes on youtube.com this week.");
    assert_eq!(t.say("How much time did I spend on YouTube over the last 10 days?"), "You spent 1 hour and 42 minutes on youtube.com over the last 10 days.");
    // An app is read from the app map: Vivaldi's 4 hours do not include the site time inside it.
    assert_eq!(t.say("How much time did I spend on Vivaldi today?"), "You spent 4 hours on Vivaldi today.");
    assert_eq!(t.say("How much time did I spend on my Mac today?"), "You spent 4 hours and 40 minutes on your Mac today.");
    assert_eq!(t.say("How much time did I spend on Steam today?"), "I don't have any usage for Steam today.");
    assert_eq!(t.teacher_calls(), 0, "no answer used the Teacher");
}

/// AC-002: "top names the most used apps and the top site".
#[test]
fn top_names_the_most_used_apps_and_the_top_site() {
    let mut t = Thread::open();
    week_of_use(&t);
    let reply = t.say("What did I use most this week?");
    assert_eq!(reply, "Most this week: Vivaldi 6h 0m, Xcode 4h 10m, Slack 30m. Top site: youtube.com 1h 42m.");
    assert!(!reply.contains("Notes"), "only the top 3 apps: {reply}");
    assert_eq!(reply.matches("youtube").count(), 1, "the site is named once and never added to its browser");
    assert_eq!(t.teacher_calls(), 0);
}

/// AC-003: "left reads each limit from its rule counter".
#[test]
fn left_reads_each_limit_from_its_rule_counter() {
    let rules = vec![time_limit("rule-001", "Social", 30), session_limit("rule-002", "Games", 5), plain_rule("rule-003", "News")];
    let mut t = Thread::with(rules.clone());
    // The day files say 5 hours were used; only the counters count for what is left.
    week_of_use(&t);
    t.counters(&rules, &[("rule-001", 18 * 60, 0), ("rule-002", 0, 3)]);
    assert_eq!(t.say("How much time is left on my limits?"), "Social has 12 minutes left today. Games has 2 of 5 opens left this week.");
    assert_eq!(t.say("How much time is left on Social?"), "Social has 12 minutes left today.");
    assert_eq!(t.say("How much time is left on Games?"), "Games has 2 of 5 opens left this week.");
    assert_eq!(t.teacher_calls(), 0);

    let mut none = Thread::with(vec![plain_rule("rule-001", "News")]);
    assert_eq!(none.say("How much time is left on my limits?"), "You have no time or session limits.");

    // A limit rule that is saved but off is not called missing.
    let mut off = time_limit("rule-001", "Social", 30);
    off.enabled = false;
    let mut all_off = Thread::with(vec![off]);
    assert_eq!(all_off.say("How much time is left on my limits?"), "Your time and session limits are off.");
}

/// site-limit-sharing follow-up: a separate rule tells each site's own time left.
#[test]
fn left_tells_each_site_of_a_separate_rule() {
    let rules = vec![separate_limit("rule-011", "AI", 5, &["chatgpt.com", "gemini.google.com"])];
    let mut t = Thread::with(rules.clone());
    t.counters(&rules, &[("rule-011::chatgpt.com", 4 * 60, 0)]);
    assert_eq!(t.say("How much time is left on my limits?"), "AI on chatgpt.com has 1 minute left today. AI on gemini.google.com has 5 minutes left today.");
    assert_eq!(t.say("How much time is left on AI?"), "AI on chatgpt.com has 1 minute left today. AI on gemini.google.com has 5 minutes left today.");
    assert_eq!(t.say("How much time is left on gemini?"), "AI on gemini.google.com has 5 minutes left today.");
    println!("left_tells_each_site_of_a_separate_rule: ok");
}

/// AC-004: "show my usage sends one usage card payload".
#[test]
fn show_my_usage_sends_one_usage_card_payload() {
    let mut t = Thread::with(vec![time_limit("rule-001", "Social", 30)]);
    week_of_use(&t);
    let res = t.turn("Show my usage");
    // The voice says "and"; the card shows "&" with the time set apart, so it can be bold.
    assert_eq!(res.speech.as_deref(), Some("You've used your Mac for 4 hours and 40 minutes today."));
    assert!(t.said.lock().unwrap().iter().all(|line| !line.contains('&')), "the sign is never spoken");
    let today = t.payload().expect("one usage_card payload");
    let card = &today["usage_card"];
    assert_eq!((card["scope"].as_str(), card["state"].as_str(), card["day"].is_null()), (Some("sites"), Some("ok"), true));
    assert_eq!(card["all"]["shown"], serde_json::json!(["You've used your Mac for ", "4 hours & 40 minutes", " today."]));
    let top = &card["all"]["apps"][0];
    assert_eq!((top["name"].as_str(), top["time"].as_str(), top["detail"].as_str(), top["note"].as_str()), (Some("Vivaldi"), Some("4h 0m"), Some("4h 0m · 86%"), Some("switched to 3 times")));
    assert_eq!(card["all"]["apps"][2]["note"], "switched to 1 time");
    assert_eq!(card["all"]["sites"][0]["name"], "youtube.com");
    assert_eq!(card["all"]["captions"], serde_json::json!({"sites": "1h 12m on websites", "apps": "4h 40m in apps"}));
    assert_eq!(card["days"].as_array().map(Vec::len), Some(0), "one day has no day bars");
    assert_eq!(card["limits"][0]["text"], "0/30m");
    assert_eq!(today["settle"]["icon"], "chart");
    assert_eq!(today["settle"]["text"], "Showed today's usage.");
    assert_eq!(t.labels(), ["Websites", "Apps"], "the days come from the question, not from a chip");
    assert_eq!(t.teacher_calls(), 0);

    // The days come from the words of the question.
    let said = t.turn("How is my usage this week?");
    assert_eq!(said.speech.as_deref(), Some("You've used your Mac for 10 hours and 41 minutes this week."));
    let week = t.payload().expect("a payload");
    assert_eq!((week["usage_card"]["days"].as_array().map(Vec::len), week["settle"]["text"].as_str()), (Some(4), Some("Showed usage this week.")));
    let said = t.turn("Show my usage for the last seven days");
    assert_eq!(said.speech.as_deref(), Some("You've used your Mac for 10 hours and 41 minutes over the last 7 days."));
    let by_words = t.payload().expect("a payload");
    let days = by_words["usage_card"]["days"].as_array().expect("seven days").clone();
    assert_eq!((days.len(), days[6]["today"].as_bool(), days[6]["label"].as_str(), days[0]["label"].as_str()), (7, Some(true), Some("Dec 10"), Some("Dec 4")));
    assert_eq!(days[5]["shown"], serde_json::json!(["You've used your Mac for ", "2 hours & 1 minute", " on December 9."]));
    assert_eq!((days[4]["takeaway"].as_str(), days[4]["empty"].as_str()), (Some("No usage on December 8."), Some("No usage on December 8.")));
    assert_eq!(by_words["settle"]["text"], "Showed 7-day usage.");

    // A pick changes the held card in place and says nothing.
    let spoken = t.said.lock().unwrap().len();
    for (id, field, want) in [("scope:apps", "scope", serde_json::json!("apps")), ("day:5", "day", serde_json::json!(5)), ("day:all", "day", serde_json::Value::Null)] {
        let res = t.pick(id).expect("the pick runs");
        assert!(res.speech.is_none(), "{id}: {:?}", res.speech);
        let now = t.payload().expect("a payload");
        assert_eq!((now["in_place"].as_bool(), &now["usage_card"][field]), (Some(true), &want), "{id}");
    }
    assert_eq!(t.said.lock().unwrap().len(), spoken, "a pick says nothing");
    for id in ["view:never", "day:9", "day:x", "scope:rules"] {
        let stale = t.pick(id).map(|res| res.speech);
        assert!(stale.is_none() || stale == Some(None), "{id} changes nothing");
        let held = t.ctx.dialog.frame.usage.as_ref().expect("the card is still held");
        assert_eq!((held["usage_card"]["scope"].as_str(), held["usage_card"]["day"].is_null()), (Some("apps"), true), "{id}");
    }

    // A follow-up while the card is up asks for the same card over other days.
    let said = t.turn("What about like for the last 10 days?");
    assert_eq!(said.speech.as_deref(), Some("You've used your Mac for 10 hours and 41 minutes over the last 10 days."));
    let ten = t.payload().expect("a payload");
    assert_eq!((ten["usage_card"]["days"].as_array().map(Vec::len), ten["usage_card"]["show_all"].as_str(), ten["settle"]["text"].as_str()), (Some(10), Some("Show all 10 days"), Some("Showed 10-day usage.")));
}

/// Small rows fold into one "other" row, so a list always adds up to its total.
#[test]
fn small_rows_fold_into_one_other_row() {
    let mut t = Thread::open();
    let sites: Vec<(String, u64, u32)> = (0..9).map(|i| (format!("site{i}.example"), if i < 6 { 6000 - 600 * i as u64 } else { 60 }, 2)).collect();
    let listed: Vec<(&str, u64, u32)> = sites.iter().map(|(name, seconds, opens)| (name.as_str(), *seconds, *opens)).collect();
    t.day("2026-12-10", &[("com.vivaldi", "Vivaldi", 30000, 3)], &listed);
    t.turn("Show my usage");
    let card = t.payload().expect("a payload")["usage_card"].clone();
    let rows = card["all"]["sites"].as_array().expect("site rows");
    assert_eq!(rows.len(), 6, "five named rows and one other row");
    let last = &rows[5];
    assert_eq!((last["name"].as_str(), last["other"].as_bool(), last["seconds"].as_u64(), last["opens"].as_u64()), (Some("4 other sites"), Some(true), Some(3180), Some(8)));
    let total: u64 = rows.iter().filter_map(|row| row["seconds"].as_u64()).sum();
    assert_eq!(total, sites.iter().map(|site| site.1).sum::<u64>(), "the rows add up to the whole list");
    assert_eq!(card["all"]["apps"].as_array().map(Vec::len), Some(1));
}

/// AC-010: "empty and unreadable usage give plain states".
#[test]
fn empty_and_unreadable_usage_give_plain_states() {
    let mut empty = Thread::open();
    assert_eq!(empty.say("Show my usage"), "No usage yet today.");
    let card = empty.payload().expect("a payload")["usage_card"].clone();
    assert_eq!((card["state"].as_str(), card["all"]["empty"].as_str(), card["scope"].as_str()), (Some("ok"), Some("No usage yet today."), Some("apps")));
    assert_eq!(card["all"]["apps"].as_array().map(Vec::len), Some(0));
    assert_eq!(empty.say("Show my usage for the last 7 days"), "No usage over the last 7 days.");
    assert_eq!(empty.say("How much time did I spend on Steam today?"), "I don't have any usage for Steam today.");

    let mut broken = Thread::open();
    broken.broken_day("2026-12-10");
    assert_eq!(broken.say("Show my usage"), "I couldn't read your usage.");
    let card: Value = broken.payload().expect("a payload")["usage_card"].clone();
    assert_eq!((card["state"].as_str(), card["note"].as_str()), (Some("unreadable"), Some("I couldn't read your usage.")));
    for list in [&card["all"]["apps"], &card["all"]["sites"], &card["days"]] {
        assert_eq!(list.as_array().map(Vec::len), Some(0), "no rows are drawn");
    }
    assert_eq!(broken.say("How much time did I spend on YouTube today?"), "I couldn't read your usage.");
}
