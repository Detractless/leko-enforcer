//! A drawn rule becomes a blocker rule whole, or every part in the way is named.

mod drawn_parts;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use drawn_parts::{app, closing, head, noon, part, sites, wait_seal};
use leko_canvas::rule_translation::{translate, Around, Part, Reading, Translated};
use leko_core::app_catalog::InstalledApp;
use leko_core::models::schedule::{Period, Sharing, Window};
use leko_core::models::{DeviceAction, Pass, PassCap, PassLength, PassRequirement, Penalty, Seal, Target, TimeBasedSchedule, UsageLimit};
use serde_json::{json, Value};

fn read_with(parts: &[Part], apps: &[InstalledApp]) -> Reading {
    translate(parts, &Around { apps, moment: &noon().moment })
}

fn read(parts: &[Part]) -> Reading {
    read_with(parts, &[])
}

/// The rule, which must also pass the blocker's own check.
fn whole(parts: &[Part]) -> Translated {
    let reading = read(parts);
    assert_eq!(reading.missing, [], "{parts:?}");
    let rule = reading.rule.expect("a finished rule");
    rule.clone().into_rule("r1".to_string(), "2027-01-04T17:00:00+00:00").validate().unwrap();
    rule
}

fn time_limit(amount: u32, unit: &str, period: &str, sharing: &str) -> Part {
    part("leko_time_limit", json!({ "LIMIT_AMOUNT": amount, "LIMIT_UNIT": unit, "PERIOD": period, "SHARING": sharing }))
}

#[test]
fn a_full_rule_keeps_every_part() {
    let rule = whole(&closing("Evenings", sites("https://YouTube.com/, reddit.com"), vec![
        part("leko_routine", json!({ "DAYS": "Mon\u{2013}Fri", "START": "9 PM", "END": "6:30 AM" })),
        time_limit(1, "Hours", "Weekly", "Separate"),
        part("leko_countdown_pass", json!({ "WAIT_AMOUNT": 2, "WAIT_UNIT": "Minutes", "ACCESS_AMOUNT": 15, "DURATION": "Minutes", "FREQUENCY": "Per day", "INTERVAL": 1, "COUNT": 3 })),
        wait_seal(10),
    ]));
    assert_eq!(rule.name, "Evenings");
    assert_eq!(rule.target, Target::SpecificWebsites { sites: vec!["youtube.com".to_string(), "reddit.com".to_string()] });
    let windows = vec![Window { start_minute: 21 * 60, end_minute: 6 * 60 + 30 }];
    assert_eq!(rule.schedule.time_based, TimeBasedSchedule::RoutineSchedule { days: vec![1, 2, 3, 4, 5], windows });
    assert_eq!(rule.schedule.usage_based, Some(UsageLimit::TimeLimit { minutes: 60, period: Period::Weekly, sharing: Sharing::Separate }));
    assert_eq!(rule.penalty, Some(Penalty::ForceClosePenalty));
    let requirement = PassRequirement::CountdownPass { wait_seconds: 120 };
    assert_eq!(rule.pass, Pass::EarnPass { requirement, length: PassLength::TimedPass { minutes: 15 }, cap: PassCap::LimitedPasses { max_per_window: 3 } });
    assert_eq!(rule.seal, Seal::CountdownSeal { wait_seconds: 600, unseal_requested_at: None });
}

#[test]
fn each_canvas_only_part_is_named_and_the_rule_is_not_handed_over() {
    let canvas_only = [
        "leko_linked", "leko_triggered", "leko_activate", "leko_extend", "leko_mute", "leko_grayscale", "leko_hide_feed", "leko_mod_text",
        "leko_physical", "leko_mental", "leko_partner", "leko_something_later",
    ];
    for kind in canvas_only {
        let reading = read(&closing("One", sites("youtube.com"), vec![part(kind, json!({}))]));
        assert_eq!(reading.rule, None, "{kind} was dropped in silence");
        assert_eq!(reading.missing.len(), 1, "{kind}: {:?}", reading.missing);
        let missing = &reading.missing[0];
        assert_eq!((missing.part.as_str(), missing.name.as_str()), (kind, format!("{kind} name").as_str()));
        assert!(missing.why.ends_with('.') && missing.why.len() > 15, "{}", missing.why);
    }
    // Two such parts are both named, not only the first.
    let both = read(&closing("One", sites("youtube.com"), vec![part("leko_mute", json!({})), part("leko_partner", json!({}))]));
    assert_eq!(both.missing.iter().map(|missing| missing.part.as_str()).collect::<Vec<_>>(), ["leko_mute", "leko_partner"]);
}

#[test]
fn supported_parts_with_settings_the_blocker_lacks_are_named_too() {
    let pages = || part("leko_topic_sites", json!({ "TOPICS": "social media" }));
    let device = |action: &str| part("leko_device", json!({ "ACTION": action }));
    let cases: Vec<(Vec<Part>, &str)> = vec![
        (closing("a", sites("youtube.com"), vec![time_limit(30, "Minutes", "Hourly", "Shared")]), "leko_time_limit"),
        (closing("b", sites("youtube.com"), vec![time_limit(30, "Seconds", "Daily", "Shared")]), "leko_time_limit"),
        (closing("c", pages(), vec![time_limit(30, "Minutes", "Daily", "Shared")]), "leko_time_limit"),
        (closing("d", sites("youtube.com/shorts"), vec![time_limit(30, "Minutes", "Daily", "Shared")]), "leko_time_limit"),
        (closing("e", sites("youtube"), vec![]), "leko_specific_sites"),
        (closing("f", sites("youtube.com"), vec![part("leko_minimize", json!({}))]), "leko_minimize"),
        (closing("g", part("leko_allow_sites", json!({ "SITES": "a.edu", "TOPICS": "education" })), vec![]), "leko_allow_sites"),
        (vec![head("h"), part("leko_manual", json!({})), device("Lock screen")], "leko_device"),
        (vec![head("i"), part("leko_manual", json!({})), device("Restart")], "leko_device"),
        (closing("j", sites("youtube.com"), vec![part("leko_routine", json!({ "DAYS": "Someday", "START": "9 AM", "END": "5 PM" }))]), "leko_routine"),
        (closing("k", sites("youtube.com"), vec![part("leko_typing_pass", json!({ "CHARACTERS": 200 }))]), "leko_typing_pass"),
        (closing("l", sites("youtube.com"), vec![wait_seal(5), wait_seal(6)]), "leko_countdown_seal"),
    ];
    for (parts, kind) in cases {
        let reading = read(&parts);
        assert_eq!(reading.rule, None, "{parts:?}");
        assert!(reading.missing.iter().any(|missing| missing.part == kind), "{kind}: {:?}", reading.missing);
    }
}

#[test]
fn an_unfinished_rule_is_not_handed_over_and_blames_no_part() {
    let mut empty = sites("youtube.com");
    empty.holes = vec!["SITES".to_string()];
    let no_penalty = vec![head("One"), part("leko_manual", json!({})), sites("youtube.com")];
    let no_target = vec![head("One"), part("leko_manual", json!({})), part("leko_close", json!({}))];
    for parts in [closing("One", empty, vec![]), no_penalty, no_target, vec![], vec![head("One")]] {
        assert_eq!(read(&parts), Reading::default(), "{parts:?}");
    }
    let mut guarded = closing("One", sites("youtube.com"), vec![]);
    guarded[3].test = Some("Limit reached".to_string());
    let reading = read(&guarded);
    assert!(reading.rule.is_none() && reading.missing[0].part == "condition");
}

#[test]
fn an_installed_app_becomes_its_app_id_and_an_unknown_app_is_named() {
    let apps = [app("Discord", "com.hnc.Discord"), app("Notes", "com.apple.Notes"), app("Steam", "com.valvesoftware.steam")];
    let listed = |kind: &str, names: &str| closing("Apps", part(kind, json!({ "APPS": names })), vec![]);
    let read = |parts: &[Part]| read_with(parts, &apps);

    let rule = read(&listed("leko_specific_apps", "discord, Steam, com.apple.notes")).rule.unwrap();
    let ids = ["com.hnc.Discord", "com.valvesoftware.steam", "com.apple.Notes"].map(str::to_string).to_vec();
    assert_eq!(rule.target, Target::SpecificApps { apps: ids });
    let allowed = read(&listed("leko_allow_apps", "Notes")).rule.unwrap();
    assert_eq!(allowed.target, Target::AllowOnlyApps { allowed_apps: vec!["com.apple.Notes".to_string()] });

    let unknown = read(&listed("leko_specific_apps", "Discord, Discrod"));
    assert!(unknown.rule.is_none());
    assert!(unknown.missing[0].why.contains("Discrod") && !unknown.missing[0].why.contains("“Discord”"), "{:?}", unknown.missing);

    // A community list names apps nobody has all of: the others are told, not hidden.
    let pack = read(&listed("leko_community_games", "Steam, Epic Games")).rule.unwrap();
    assert_eq!(pack.target, Target::SpecificApps { apps: vec!["com.valvesoftware.steam".to_string()] });
    assert!(pack.notes[0].contains("Epic Games"), "{:?}", pack.notes);
}

#[test]
fn written_times_mean_what_a_person_means() {
    let once = |start: &str, end: &str| {
        let rule = read(&closing("Once", sites("youtube.com"), vec![part("leko_once", json!({ "START": start, "END": end }))]));
        rule.rule.map(|rule| match rule.schedule.time_based {
            TimeBasedSchedule::OneTimeSchedule { start_at, end_at } => (start_at, end_at),
            other => panic!("{other:?}"),
        })
    };
    // The test clock is Monday, January 4, at noon in New York.
    let span = |from: &str, to: &str| Some((format!("2027-01-{from}:00-05:00"), format!("2027-01-{to}:00-05:00")));
    assert_eq!(once("Today 1 PM", "Today 5 PM"), span("04T13:00", "04T17:00"));
    assert_eq!(once("10 PM", "6 AM"), span("04T22:00", "05T06:00"));
    assert_eq!(once("Tomorrow at 9 AM", "5:30 PM"), span("05T09:00", "05T17:30"));
    assert_eq!(once("Friday 9 AM", "Friday 10 AM"), span("08T09:00", "08T10:00"));
    assert_eq!(once("Now", "In 2 hours"), span("04T12:00", "04T14:00"));
    assert_eq!(once("Today 8 AM", "Today 9 AM"), None, "a time that has passed was taken");
    assert_eq!(once("Today 9", "Today 10"), None, "a bare hour could be morning or evening");
}

#[test]
fn a_whole_device_rule_takes_its_action_from_its_penalty_part() {
    let evening = || part("leko_routine", json!({ "DAYS": "Every day", "START": "11 PM", "END": "6 AM" }));
    let bed = |target: Value, rest: Vec<Part>| [vec![head("Bed"), part("leko_manual", json!({})), part("leko_device", target)], rest].concat();
    let plain = |kind: &str| part(kind, json!({}));
    let named = |parts: &[Part]| {
        let reading = read(parts);
        assert_eq!(reading.rule, None, "{parts:?}");
        reading.missing.into_iter().map(|missing| (missing.part, missing.why)).collect::<Vec<_>>()
    };

    let actions = [
        ("leko_lock", "Lock screen", DeviceAction::LockScreen),
        ("leko_logout", "Log off", DeviceAction::Logoff),
        ("leko_shutdown", "Shut down", DeviceAction::Shutdown),
    ];
    for (kind, earlier, action) in actions {
        let wanted = (Target::WholeDevice { action }, None);
        let rule = whole(&bed(json!({}), vec![evening(), plain(kind)]));
        assert_eq!((rule.target, rule.penalty), wanted, "{kind}");
        // The earlier page kept the action in the target part.
        let rule = whole(&bed(json!({ "ACTION": earlier }), vec![evening()]));
        assert_eq!((rule.target, rule.penalty), wanted, "{earlier}");

        for endless in [vec![plain(kind)], vec![plain("leko_always"), plain(kind)]] {
            let why = named(&bed(json!({}), endless));
            assert!(why.len() == 1 && why[0].0 == "leko_device" && why[0].1.contains("schedule with an end"), "{kind}: {why:?}");
        }
        let on_site = named(&[head("Site"), plain("leko_manual"), sites("youtube.com"), plain(kind)]);
        assert!(on_site.len() == 1 && on_site[0].0 == kind && on_site[0].1.contains("whole device only"), "{on_site:?}");
    }

    let restart = named(&bed(json!({}), vec![evening(), plain("leko_restart")]));
    assert!(restart.len() == 1 && restart[0].0 == "leko_restart" && restart[0].1.contains("restart"), "{restart:?}");
    let two = named(&bed(json!({}), vec![evening(), plain("leko_lock"), plain("leko_shutdown")]));
    assert!(two.len() == 1 && two[0].0 == "leko_shutdown", "{two:?}");
    let close = named(&bed(json!({}), vec![evening(), plain("leko_close")]));
    assert!(close.len() == 1 && close[0].0 == "leko_close", "{close:?}");
    // With no penalty yet the rule is unfinished, and no part is to blame.
    assert_eq!(read(&bed(json!({}), vec![evening()])), Reading::default());
}

/// Every part name in the page's own lists, so a part that is added later can not be forgotten.
fn offered() -> BTreeSet<String> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("ui/scripts/parts");
    let mut kinds = BTreeSet::new();
    for file in std::fs::read_dir(folder).unwrap() {
        let code = std::fs::read_to_string(file.unwrap().path()).unwrap();
        for (start, _) in code.match_indices("leko_") {
            let kind: String = code[start..].chars().take_while(|c| c.is_ascii_lowercase() || *c == '_').collect();
            if !kind.ends_with('_') {
                kinds.insert(kind);
            }
        }
    }
    // Seals are listed there without the first half of their name.
    kinds.extend(["no_seal", "countdown_seal", "queued", "typing_seal", "window_seal", "active_seal", "partner", "restart_seal"].map(|seal| format!("leko_{seal}")));
    kinds
}

#[test]
fn every_part_on_the_page_is_enforced_or_named() {
    let pass = |mut fields: Value| {
        fields.as_object_mut().unwrap().extend(json!({ "DURATION": "Minutes", "ACCESS_AMOUNT": 10, "FREQUENCY": "Per day", "COUNT": 2, "INTERVAL": 1 }).as_object().unwrap().clone());
        fields
    };
    let hour = json!({ "WAIT_AMOUNT": 1, "WAIT_UNIT": "Hours" });
    let window = json!({ "DAYS": "Sunday", "START": "9 AM", "END": "10 AM" });
    // The parts Leko carries out, with the settings the page gives them.
    let enforced: BTreeMap<&str, Value> = BTreeMap::from([
        ("leko_manual", json!({})), ("leko_scheduled", json!({})),
        ("leko_specific_apps", json!({ "APPS": "Steam" })), ("leko_allow_apps", json!({ "APPS": "Steam" })),
        ("leko_specific_sites", json!({ "SITES": "youtube.com" })), ("leko_allow_sites", json!({ "SITES": "kennesaw.edu" })),
        ("leko_topic_sites", json!({ "TOPICS": "social media" })), ("leko_custom_site", json!({ "DESCRIPTION": "Short videos" })),
        ("leko_device", json!({})), ("leko_lock", json!({})), ("leko_logout", json!({})), ("leko_shutdown", json!({})),
        ("leko_close", json!({})), ("leko_minimize", json!({})),
        ("leko_always", json!({})), ("leko_once", json!({ "START": "Today 1 PM", "END": "Today 5 PM" })), ("leko_routine", window.clone()),
        ("leko_pomodoro", json!({ "WORK": 25, "WORK_UNIT": "Minutes", "BREAK": 5, "BREAK_UNIT": "Minutes", "CYCLES": 4 })),
        ("leko_time_limit", json!({ "LIMIT_AMOUNT": 30, "LIMIT_UNIT": "Minutes", "PERIOD": "Daily", "SHARING": "Shared" })),
        ("leko_session_limit", json!({ "MAX": 3, "PERIOD": "Daily" })),
        ("leko_no_pass", json!({})), ("leko_countdown_pass", pass(hour.clone())), ("leko_typing_pass", pass(json!({ "CHARACTERS": 30 }))),
        ("leko_engagement", pass(json!({ "TARGETS": "Steam", "WAIT_AMOUNT": 10, "WAIT_UNIT": "Minutes" }))),
        ("leko_no_seal", json!({})), ("leko_countdown_seal", hour.clone()), ("leko_queued", hour), ("leko_window_seal", window),
        ("leko_typing_seal", json!({ "MODE": "Random text", "LENGTH": 100 })),
        ("leko_active_seal", json!({ "BUFFER": 15, "BUFFER_UNIT": "Minutes" })), ("leko_restart_seal", json!({ "RESTARTS": 1 })),
    ]);
    let apps = [app("Steam", "com.valvesoftware.steam")];
    let offered = offered();
    assert!(offered.len() > 50, "the page's lists were not found: {offered:?}");
    for kind in offered.iter().filter(|kind| *kind != "leko_rule") {
        let is = |kinds: &[&str]| kinds.contains(&kind.as_str());
        let fields = match (enforced.get(kind.as_str()), kind.strip_prefix("leko_community_")) {
            (Some(fields), _) => fields.clone(),
            (None, Some(list)) if list.ends_with("_apps") => json!({ "APPS": "Steam, Roblox" }),
            (None, Some(list)) if list.ends_with("_sites") => json!({ "SITES": "reddit.com" }),
            (None, Some(_)) => json!({ "TOPICS": "movies" }),
            (None, None) => json!({}),
        };
        let carried_out = enforced.contains_key(kind.as_str()) || kind.starts_with("leko_community_");
        // A whole rule around the part, with each place taken only once.
        let drawn = part(kind, fields);
        let device = is(&["leko_device", "leko_lock", "leko_logout", "leko_shutdown", "leko_restart"]);
        let target = kind.starts_with("leko_community_")
            || is(&["leko_specific_apps", "leko_allow_apps", "leko_specific_sites", "leko_allow_sites", "leko_topic_sites", "leko_custom_site", "leko_device"]);
        let mut parts = vec![head("One")];
        if !is(&["leko_manual", "leko_scheduled"]) {
            parts.push(part("leko_manual", json!({})));
        }
        if !target {
            parts.push(if device { part("leko_device", json!({})) } else { part("leko_specific_apps", json!({ "APPS": "Steam" })) });
        }
        if device {
            parts.push(part("leko_routine", json!({ "DAYS": "Every day", "START": "11 PM", "END": "6 AM" })));
        }
        if is(&["leko_device"]) {
            parts.push(part("leko_lock", json!({})));
        } else if !device && !is(&["leko_close", "leko_minimize"]) {
            parts.push(part("leko_close", json!({})));
        }
        parts.push(drawn);

        let reading = read_with(&parts, &apps);
        if carried_out {
            assert!(reading.missing.is_empty() && reading.rule.is_some(), "{kind} is not enforced: {reading:?}");
        } else {
            assert!(reading.rule.is_none(), "{kind} was dropped in silence");
            assert!(reading.missing.iter().any(|missing| missing.part == *kind && missing.why.ends_with('.')), "{kind} is not named: {reading:?}");
        }
    }
}
