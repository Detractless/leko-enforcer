//! site-recording-note: when a running browser has no connected Leko extension, or a past day has
//! browser time and no site, the answers and the card say that site time was not recorded.

use leko_core::enforcement::browser_guard::guard_files::{write_json_atomic, BrowserProtection, BrowserStatusEntry, GuardStatus, STATUS_FILE};

use crate::fixtures::{start_now, Thread};

const NOTE: &str = "Site time is not being recorded in Vivaldi. Turn on the Leko extension there.";
const BROWSER_APP: (&str, &str, u64, u32) = ("com.vivaldi.Vivaldi", "Vivaldi", 3600, 1);

fn entry(id: &str, name: &str, protection: BrowserProtection) -> BrowserStatusEntry {
    BrowserStatusEntry { bundle_id: id.into(), name: name.into(), pid: 7, protection, heartbeat_age_ms: None, closing_in_s: None }
}

/// Writes the enforcer's status file next to the rules file, `age_ms` old at the scripted now.
fn status(t: &Thread, age_ms: i64, browsers: Vec<BrowserStatusEntry>) {
    let written_at_ms = start_now().moment.utc.timestamp_millis() - age_ms;
    write_json_atomic(&t.rules.with_file_name(STATUS_FILE), &GuardStatus { written_at_ms, armed: true, browsers }).unwrap();
}

fn vivaldi(protection: BrowserProtection) -> BrowserStatusEntry {
    entry("com.vivaldi.Vivaldi", "Vivaldi", protection)
}

/// AC-001: "an answer about a site's time says when site time is not recorded"
#[test]
fn a_site_question_says_when_site_time_is_not_recorded() {
    let mut t = Thread::open();
    t.day("2026-12-10", &[BROWSER_APP], &[]);
    // Two browsers run: Chrome is connected and Vivaldi is not.
    status(&t, 2_000, vec![entry("com.google.Chrome", "Chrome", BrowserProtection::Protected), vivaldi(BrowserProtection::Unprotected)]);
    assert_eq!(t.say("How much time did I spend on Netflix today?"), NOTE);
    assert_eq!(t.say("How much time did I spend on Vivaldi today?"), "You spent 1 hour on Vivaldi today.", "an app answer stays as it is");
    assert_eq!(t.teacher_calls(), 0);
    // An app used on an earlier day and not today is still an app: no word about sites.
    let mut app = Thread::open();
    app.day("2026-12-08", &[("com.xcode", "Xcode", 1200, 1)], &[]);
    app.day("2026-12-10", &[BROWSER_APP], &[]);
    status(&app, 2_000, vec![vivaldi(BrowserProtection::Unprotected)]);
    assert_eq!(app.say("How much time did I spend on Xcode today?"), "I don't have any usage for Xcode today.");
}

/// AC-003: "the usage card carries one note when site time is not recorded"
#[test]
fn the_usage_card_carries_one_note_when_site_time_is_not_recorded() {
    let mut t = Thread::open();
    t.day("2026-12-10", &[BROWSER_APP], &[]);
    status(&t, 1_000, vec![vivaldi(BrowserProtection::Unprotected)]);
    assert_eq!(t.say("Show my usage"), "You've used your Mac for 1 hour today.");
    let card = t.payload().expect("a payload")["usage_card"].clone();
    assert_eq!((card["state"].as_str(), card["note"].as_str()), (Some("ok"), Some("Site time is not recorded in Vivaldi.")));
    assert_eq!(card.to_string().matches("not recorded in").count(), 1, "one note and no more");
    // More than one browser is a count, so the note stays one short line.
    status(&t, 1_000, vec![vivaldi(BrowserProtection::Unprotected), entry("com.google.Chrome", "Google Chrome", BrowserProtection::Closing)]);
    t.say("Show my usage");
    assert_eq!(t.payload().expect("a payload")["usage_card"]["note"].as_str(), Some("Site time is not recorded in 2 browsers."));
}

/// AC-005: "no note when every browser is connected or nothing is known"
#[test]
fn no_note_when_every_browser_is_connected_or_nothing_is_known() {
    let cases: Vec<(&str, Box<dyn Fn(&Thread)>)> = vec![
        ("connected", Box::new(|t| status(t, 1_000, vec![vivaldi(BrowserProtection::Protected)]))),
        ("starting up", Box::new(|t| status(t, 1_000, vec![vivaldi(BrowserProtection::StartingUp)]))),
        ("no browser runs", Box::new(|t| status(t, 1_000, Vec::new()))),
        ("older than 10 seconds", Box::new(|t| status(t, 11_000, vec![vivaldi(BrowserProtection::Unprotected)]))),
        ("missing", Box::new(|_| {})),
        ("broken", Box::new(|t| std::fs::write(t.rules.with_file_name(STATUS_FILE), b"{ not json").unwrap())),
        ("half written", Box::new(|t| std::fs::write(t.rules.with_file_name(STATUS_FILE), br#"{"written_at_ms": 17"#).unwrap())),
        ("empty", Box::new(|t| std::fs::write(t.rules.with_file_name(STATUS_FILE), b"").unwrap())),
    ];
    for (name, set_up) in cases {
        let mut t = Thread::open();
        t.day("2026-12-10", &[BROWSER_APP], &[]);
        set_up(&t);
        assert_eq!(t.say("How much time did I spend on Netflix today?"), "I don't have any usage for Netflix today.", "{name}");
        t.say("Show my usage");
        let card = t.payload().expect("a payload")["usage_card"].clone();
        assert_eq!(card["note"].as_str(), Some(""), "{name}");
    }
    // The extension is turned back on: the next status clears the note.
    let mut t = Thread::open();
    t.day("2026-12-10", &[BROWSER_APP], &[]);
    status(&t, 1_000, vec![vivaldi(BrowserProtection::Unprotected)]);
    assert_eq!(t.say("How much time did I spend on Netflix today?"), NOTE);
    status(&t, 500, vec![vivaldi(BrowserProtection::Protected)]);
    assert_eq!(t.say("How much time did I spend on Netflix today?"), "I don't have any usage for Netflix today.");
}

/// AC-006: "a day with browser time and no sites is named as not recorded"
#[test]
fn a_day_with_browser_time_and_no_sites_is_named_as_not_recorded() {
    let mut t = Thread::open();
    t.day("2026-12-09", &[("com.vivaldi.Vivaldi", "Vivaldi", 600, 1), ("com.xcode", "Xcode", 60, 1)], &[]);
    assert_eq!(t.say("How much time did I spend on Netflix yesterday?"), "No site time was recorded yesterday.");
    // Under 10 minutes of browser time is plain no use, and so is a day that has a site.
    let mut short = Thread::open();
    short.day("2026-12-09", &[("com.vivaldi.Vivaldi", "Vivaldi", 599, 1)], &[]);
    assert_eq!(short.say("How much time did I spend on Netflix yesterday?"), "I don't have any usage for Netflix yesterday.");
    let mut sited = Thread::open();
    sited.day("2026-12-09", &[("com.vivaldi.Vivaldi", "Vivaldi", 3600, 1)], &[("youtube.com", 600, 1)]);
    assert_eq!(sited.say("How much time did I spend on Netflix yesterday?"), "I don't have any usage for Netflix yesterday.");
    // An app that is not a browser never makes the claim.
    let mut app = Thread::open();
    app.day("2026-12-09", &[("com.xcode", "Xcode", 7200, 1)], &[]);
    assert_eq!(app.say("How much time did I spend on Netflix yesterday?"), "I don't have any usage for Netflix yesterday.");
}
