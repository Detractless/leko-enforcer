//! usage-full-list: the full list of a period, the unchanged "most used" answer, and the plain
//! states of an empty period and a day file that cannot be read.

use leko_voice::dialog::usage_answers::period_words::Period;
use leko_voice::dialog::usage_answers::spent_top_answers::full_list;

use crate::fixtures::{start_now, Thread};

/// Today: 12 apps and 12 sites with a minute or more, and one app and one site under a minute.
fn busy_day(t: &Thread) {
    let names: Vec<(String, String)> = (1..=13).map(|i| (format!("com.app{i:02}"), format!("App {i:02}"))).collect();
    let apps: Vec<(&str, &str, u64, u32)> = names
        .iter()
        .enumerate()
        .map(|(n, (id, name))| (id.as_str(), name.as_str(), if n == 12 { 59 } else { (12 - n as u64) * 900 }, 1))
        .collect();
    let domains: Vec<String> = (1..=13).map(|i| format!("site{i:02}.com")).collect();
    let sites: Vec<(&str, u64, u32)> =
        domains.iter().enumerate().map(|(n, domain)| (domain.as_str(), if n == 12 { 59 } else { (12 - n as u64) * 120 }, 1)).collect();
    t.day("2026-12-10", &apps, &sites);
}

/// AC-001: "the full list names every app and site and counts the rest".
#[test]
fn the_full_list_names_every_app_and_site_and_counts_the_rest() {
    let t = Thread::open();
    busy_day(&t);
    let said = full_list(Period::Today, &t.rules, &start_now());
    let apps = "App 01 3h 0m, App 02 2h 45m, App 03 2h 30m, App 04 2h 15m, App 05 2h 0m, App 06 1h 45m, App 07 1h 30m, App 08 1h 15m, App 09 1h 0m, App 10 45m";
    let sites = "site01.com 24m, site02.com 22m, site03.com 20m, site04.com 18m, site05.com 16m, site06.com 14m, site07.com 12m, site08.com 10m, site09.com 8m, site10.com 6m";
    assert_eq!(said, format!("Apps today: {apps}, and 2 more. Sites: {sites}, and 2 more."));
    assert!(!said.contains("App 13") && !said.contains("site13"), "under a minute is left out and not counted: {said}");

    // Three apps and one site: all of them, and nothing is counted as more.
    let small = Thread::open();
    small.day("2026-12-10", &[("com.a", "Alpha", 3600, 1), ("com.b", "Beta", 600, 1), ("com.c", "Gamma", 60, 1)], &[("one.example", 600, 1)]);
    assert_eq!(full_list(Period::Today, &small.rules, &start_now()), "Apps today: Alpha 1h 0m, Beta 10m, Gamma 1m. Sites: one.example 10m.");
}

/// AC-005: "the most used answer still names three apps and one site".
#[test]
fn the_most_used_answer_still_names_three_apps_and_one_site() {
    let mut t = Thread::open();
    busy_day(&t);
    let said = t.say("What did I use most today?");
    assert_eq!(said, "Most today: App 01 3h 0m, App 02 2h 45m, App 03 2h 30m. Top site: site01.com 24m.");
    assert!(!said.contains("App 04") && !said.contains("site02"), "{said}");
}

/// AC-006: "an empty period and an unreadable day each say what happened".
#[test]
fn an_empty_period_and_an_unreadable_day_each_say_what_happened() {
    let none = Thread::open();
    assert_eq!(full_list(Period::Today, &none.rules, &start_now()), "I don't have any usage today yet.");
    // Only use under a minute is no use.
    let brief = Thread::open();
    brief.day("2026-12-10", &[("com.a", "Alpha", 59, 1)], &[("one.example", 30, 1)]);
    assert_eq!(full_list(Period::Today, &brief.rules, &start_now()), "I don't have any usage today yet.");
    // A day file cut off halfway is unreadable, never zero use.
    let broken = Thread::open();
    broken.broken_day("2026-12-10");
    assert_eq!(full_list(Period::Today, &broken.rules, &start_now()), "I couldn't read your usage.");
    broken.day("2026-12-09", &[("com.a", "Alpha", 3600, 1)], &[]);
    assert_eq!(full_list(Period::ThisWeek, &broken.rules, &start_now()), "I couldn't read your usage.");
}
