//! usage-qa-and-card: the spent, top and left answers, the usage card payload and its plain
//! states. Every thread runs on a scripted clock; a router that counts its calls proves that no
//! answer reached the Teacher.

mod fixtures;

use fixtures::{plain_rule, separate_limit, session_limit, time_limit, week_of_use, Thread};
use serde_json::Value;

/// AC-001: "spent answers come from the day files with no Teacher call".
#[test]
fn spent_answers_come_from_the_day_files_with_no_teacher_call() {
    let mut t = Thread::open();
    week_of_use(&t);
    assert_eq!(t.say("How much time did I spend on YouTube today?"), "You spent 1 hour 12 minutes on youtube.com today.");
    assert_eq!(t.say("how much time did i spend on youtube dot com today"), "You spent 1 hour 12 minutes on youtube.com today.");
    assert_eq!(t.say("How much time did I spend on youtube.com yesterday?"), "You spent 30 minutes on youtube.com yesterday.");
    assert_eq!(t.say("How much time did I spend on YouTube this week?"), "You spent 1 hour 42 minutes on youtube.com this week.");
    // An app is read from the app map: Vivaldi's 4 hours do not include the site time inside it.
    assert_eq!(t.say("How much time did I spend on Vivaldi today?"), "You spent 4 hours on Vivaldi today.");
    assert_eq!(t.say("How much time did I spend on my Mac today?"), "You spent 4 hours 40 minutes on your Mac today.");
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
    assert_eq!(res.speech.as_deref(), Some("You've used your Mac for 4 hours 40 minutes today."));
    let today = t.payload().expect("one usage_card payload");
    let card = &today["usage_card"];
    assert_eq!((card["view"].as_str(), card["scope"].as_str(), card["state"].as_str()), (Some("today"), Some("apps"), Some("ok")));
    assert_eq!(card["today"]["apps"][0]["name"], "Vivaldi");
    assert_eq!(card["today"]["apps"][0]["time"], "4h 0m");
    assert_eq!(card["today"]["sites"][0]["name"], "youtube.com");
    assert_eq!(card["week"]["days"].as_array().map(Vec::len), Some(7));
    assert_eq!(card["week"]["days"][6]["today"], true);
    assert_eq!(card["limits"][0]["text"], "0/30m");
    assert_eq!(today["settle"]["icon"], "chart");
    assert_eq!(today["settle"]["text"], "Showed today's usage.");
    assert_eq!(t.labels(), ["Today", "7 Days", "Websites", "Apps"], "the same views as chips");
    assert_eq!(t.teacher_calls(), 0);

    // The words for this week open on 7 Days, and a chip gives the same payload.
    let said = t.turn("How is my usage this week?");
    assert_eq!(said.speech.as_deref(), Some("You've used your Mac for 10 hours 41 minutes over the last 7 days."));
    let by_words = t.payload().expect("a payload");
    assert_eq!(by_words["usage_card"]["view"], "week");
    assert_eq!(by_words["settle"]["text"], "Showed 7-day usage.");
    t.turn("Show my usage");
    let spoken = t.said.lock().unwrap().len();
    let res = t.pick("view:week").expect("the chip runs");
    assert!(res.speech.is_none(), "{:?}", res.speech);
    assert_eq!(t.said.lock().unwrap().len(), spoken, "a chip says nothing");
    let mut by_chip = t.payload().expect("a payload");
    assert_eq!(by_chip["in_place"], true);
    by_chip.as_object_mut().unwrap().remove("in_place");
    assert_eq!(by_chip, by_words, "typed words and a chip give the same card");
    let stale = t.pick("view:never").map(|res| res.speech);
    assert!(stale.is_none() || stale == Some(None), "an unknown id changes nothing");
}

/// AC-010: "empty and unreadable usage give plain states".
#[test]
fn empty_and_unreadable_usage_give_plain_states() {
    let mut empty = Thread::open();
    assert_eq!(empty.say("Show my usage"), "No usage yet today.");
    let card = empty.payload().expect("a payload")["usage_card"].clone();
    assert_eq!((card["state"].as_str(), card["empty_row"].as_str()), (Some("ok"), Some("No usage yet today.")));
    assert_eq!(card["today"]["apps"].as_array().map(Vec::len), Some(0));
    assert_eq!(card["week"]["apps"].as_array().map(Vec::len), Some(0));
    assert_eq!(empty.say("How much time did I spend on Steam today?"), "I don't have any usage for Steam today.");

    let mut broken = Thread::open();
    broken.broken_day("2026-12-10");
    assert_eq!(broken.say("Show my usage"), "I couldn't read your usage.");
    let card: Value = broken.payload().expect("a payload")["usage_card"].clone();
    assert_eq!((card["state"].as_str(), card["note"].as_str()), (Some("unreadable"), Some("I couldn't read your usage.")));
    for list in [&card["today"]["apps"], &card["today"]["sites"], &card["week"]["apps"], &card["week"]["sites"]] {
        assert_eq!(list.as_array().map(Vec::len), Some(0), "no rows are drawn");
    }
    assert_eq!(broken.say("How much time did I spend on YouTube today?"), "I couldn't read your usage.");
}
