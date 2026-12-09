//! Browser guard decisions: heartbeat files, protection, running browsers, arming, countdowns,
//! closing, grace and restart. Everything runs on fakes and temp folders, never on real apps.

use std::fs;
use std::io::sink;

use super::guard_fakes::*;
use leko_cli::browser_guard::browser_closer::{run_close_step, CloseOutcome, CloseStep};
use leko_cli::browser_guard::countdown_store::{load_countdowns, save_countdowns, CountdownFile, SavedCountdown};
use leko_cli::browser_guard::guard_arming::{armed_for_targets, guard_armed, target_arms_guard, HARD_SAFETY_ALWAYS_ON};
use leko_cli::browser_guard::guard_tick::{GuardAction, GuardState};
use leko_cli::browser_guard::running_browsers::{is_never_touched, observe_running_browsers, running_browsers, RunningApp};
use leko_cli::browser_guard::GuardRuntime;
use leko_core::enforcement::browser_guard::{
    countdown_path, events_after, heartbeat_file, read_heartbeat, write_heartbeat, BrowserProtection, GuardEventKind,
    HeartbeatRecord, JsonRead,
};
use leko_core::models::{DeviceAction, Target};

fn protection_of(dir: &std::path::Path, bundle: &str, now_ms: i64) -> bool {
    let running = running_browsers(&[app(50, Some(bundle))], 1);
    observe_running_browsers(&running, dir, now_ms, &mut Vec::new())[0].protected
}

fn start(dir: &std::path::Path, now_ms: i64) -> GuardRuntime {
    GuardRuntime::start(config(dir), now_ms, &mut sink())
}

#[test]
fn heartbeat_files_are_atomic_per_browser_and_bad_ones_count_as_unprotected() {
    let dir = temp("files");
    let writers: Vec<_> = [VIVALDI, CHROME]
        .into_iter()
        .map(|bundle| {
            let dir = dir.clone();
            std::thread::spawn(move || {
                for seq in 0..100 {
                    write_heartbeat(&dir, &HeartbeatRecord { seq, ..beat(bundle, NOW) }).unwrap();
                    assert!(matches!(read_heartbeat(&dir, bundle), JsonRead::Ok(_)), "never a half written file");
                }
            })
        })
        .collect();
    for writer in writers {
        writer.join().unwrap();
    }
    for bundle in [VIVALDI, CHROME] {
        let JsonRead::Ok(record) = read_heartbeat(&dir, bundle) else { panic!("{bundle} lost its record") };
        assert_eq!((record.bundle_id.as_str(), record.seq), (bundle, 99));
    }
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 2, "one file per browser and no temp leftovers");

    fs::write(heartbeat_file(&dir, "com.brave.Browser"), b"{\"bundle_id\": \"com.brave.Br").unwrap();
    fs::write(heartbeat_file(&dir, "company.thebrowser.Browser"), b"").unwrap();
    let apps: Vec<_> = ["com.brave.Browser", "company.thebrowser.Browser", "com.operasoftware.Opera", VIVALDI]
        .iter()
        .enumerate()
        .map(|(index, bundle)| app(index as i32 + 1, Some(bundle)))
        .collect();
    let before = fs::read(heartbeat_file(&dir, "com.brave.Browser")).unwrap();
    let mut problems = Vec::new();
    let seen = observe_running_browsers(&running_browsers(&apps, 99), &dir, NOW + 1000, &mut problems);
    let protected: Vec<(&str, bool)> = seen.iter().map(|item| (item.name.as_str(), item.protected)).collect();
    assert_eq!(protected, vec![("Brave", false), ("Arc", false), ("Opera", false), ("Vivaldi", true)]);
    assert_eq!(problems.len(), 2, "the corrupt and the empty file are reported: {problems:?}");
    assert_eq!(before, fs::read(heartbeat_file(&dir, "com.brave.Browser")).unwrap(), "a reader never rewrites");
    assert!(!heartbeat_file(&dir, "com.operasoftware.Opera").exists(), "a reader never creates a file");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_browser_is_protected_only_with_a_fresh_heartbeat_from_the_pinned_extension() {
    let dir = temp("fresh");
    let check = |received: i64, expect: bool, why: &str| {
        write_heartbeat(&dir, &beat(VIVALDI, received)).unwrap();
        assert_eq!(protection_of(&dir, VIVALDI, NOW), expect, "{why}");
    };
    check(NOW - 3_000, true, "3 s old");
    check(NOW - 15_000, true, "exactly 15 s old is still fresh");
    check(NOW - 15_001, false, "15.001 s old is stale");
    check(NOW - 3_600_000, false, "an hour old");
    check(NOW + 1_500, true, "a small clock skew is fine");
    check(NOW + 2_001, false, "more than 2 s in the future");
    write_heartbeat(&dir, &HeartbeatRecord { extension_id: "abcdefghijklmnopabcdefghijklmnop".into(), ..beat(VIVALDI, NOW) }).unwrap();
    assert!(!protection_of(&dir, VIVALDI, NOW), "another extension never protects");
    write_heartbeat(&dir, &HeartbeatRecord { incognito_allowed: false, ..beat(VIVALDI, NOW) }).unwrap();
    assert!(!protection_of(&dir, VIVALDI, NOW), "no private window access means unprotected");
    write_heartbeat(&dir, &beat("com.apple.Safari", NOW)).unwrap();
    assert!(!protection_of(&dir, "com.apple.Safari", NOW), "Safari has no Leko extension");
    assert!(!protection_of(&dir, "com.google.Chrome", NOW), "no heartbeat file at all");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn running_browsers_come_from_the_os_app_list_not_from_heartbeats() {
    let dir = temp("running");
    write_heartbeat(&dir, &beat("org.mozilla.firefox", NOW)).unwrap();
    let apps = vec![
        app(11, Some("com.vivaldi.Vivaldi.helper")),
        app(12, Some("com.vivaldi.Vivaldi.helper")),
        app(10, Some(VIVALDI)),
        app(20, Some(CHROME)),
        app(30, Some("com.apple.Safari")),
        app(40, Some("com.apple.TextEdit")),
        app(41, Some("com.google.Chrome.helper")),
        app(60, Some("org.mozilla.firefox.helper")),
    ];
    let found = running_browsers(&apps, 1);
    let names: Vec<(&str, i32)> = found.iter().map(|item| (item.name, item.pid)).collect();
    assert_eq!(names, vec![("Safari", 30), ("Chrome", 20), ("Vivaldi", 10)], "one Vivaldi on its main pid, no Firefox");
    let seen = observe_running_browsers(&found, &dir, NOW, &mut Vec::new());
    let chrome = seen.iter().find(|item| item.name == "Chrome").unwrap();
    assert!(!chrome.protected && chrome.heartbeat_age_ms.is_none(), "running with no heartbeat file is unprotected");
    assert!(running_browsers(&[app(11, Some("com.vivaldi.Vivaldi.helper"))], 1).is_empty(), "a helper alone is not a browser");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_guard_is_armed_by_any_website_rule_and_by_hard_safety_alone() {
    let sites = Target::SpecificWebsites { sites: vec!["a.test".into()] };
    let allow = Target::AllowOnlyWebsites { allowed_sites: vec![], allowed_topics: vec![] };
    let pack = Target::TopicDetectedWebsites { topics: vec![], policy_packs: vec!["social_media".into()] };
    let custom = Target::CustomWebsiteRule { text: "no news".into(), yes_description: None, no_description: None };
    let apps = Target::SpecificApps { apps: vec!["x".into()] };
    let device = Target::WholeDevice { action: DeviceAction::Lock };
    for target in [&sites, &allow, &pack, &custom] {
        assert!(target_arms_guard(target) && guard_armed(true, false));
    }
    assert!(!target_arms_guard(&apps) && !target_arms_guard(&device));
    assert!(!guard_armed(false, false) && guard_armed(false, true));
    assert!(HARD_SAFETY_ALWAYS_ON, "hard safety has no switch, so it is always on");
    assert!(armed_for_targets(&[]), "an empty rule list still arms the guard through hard safety");
    assert!(armed_for_targets(&[&apps, &device]));
}

#[test]
fn an_unprotected_browser_is_warned_once_then_closed_after_30_s_and_a_heartbeat_cancels_it() {
    let mut state = GuardState::new(NOW);
    let (mut warned, mut asked) = (0, 0);
    for second in 1..=60 {
        let out = state.tick(NOW + second * 1000, true, &[seen(VIVALDI, 7, OLD, false)]);
        warned += warns(&out.actions);
        asked += quits(&out.actions);
        if second < 20 {
            assert_eq!(out.entries[0].protection, BrowserProtection::StartingUp, "second {second}");
        }
        if second == 20 {
            assert_eq!((warns(&out.actions), out.entries[0].closing_in_s), (1, Some(30)));
        }
        assert!(second >= 50 || asked == 0, "closed too early at second {second}");
    }
    assert_eq!((warned, asked), (1, 1));

    let mut state = GuardState::new(NOW);
    let mut actions = Vec::new();
    for second in 1..=100 {
        actions.extend(state.tick(NOW + second * 1000, true, &[seen(VIVALDI, 7, OLD, second >= 40)]).actions);
    }
    assert_eq!(actions.len(), 1, "a heartbeat at 40 s cancels silently, only the warning remains: {actions:?}");
    assert!(matches!(actions[0], GuardAction::Warn { seconds_left: 30, .. }));

    let dir = temp("events");
    let fake = FakeApps::with(vec![old_app(7, VIVALDI)]);
    let mut runtime = start(&dir, NOW);
    let mut system = fake.clone();
    for second in 1..=60 {
        runtime.run(&mut system, true, NOW + second * 1000, false, &mut sink());
    }
    let events = events_after(&config(&dir).events_path, 0);
    let kinds: Vec<(GuardEventKind, i64, &str)> = events.iter().map(|e| (e.kind, e.seconds_left, e.name.as_str())).collect();
    assert_eq!(kinds, vec![(GuardEventKind::Warning, 30, "Vivaldi"), (GuardEventKind::Closed, 0, "Vivaldi")]);
    assert_eq!(fake.0.borrow().asked, vec![(7, VIVALDI.to_string())]);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn close_asks_to_quit_then_force_quits_after_5_s_and_rechecks_identity() {
    let dir = temp("close");
    let fake = FakeApps::with(vec![old_app(7, VIVALDI)]);
    let mut runtime = start(&dir, NOW);
    let mut system = fake.clone();
    let (mut asked_at, mut forced_at) = (0, Vec::new());
    for second in 1..=70 {
        runtime.run(&mut system, true, NOW + second * 1000, false, &mut sink());
        let world = fake.0.borrow();
        if asked_at == 0 && !world.asked.is_empty() {
            asked_at = second;
        }
        if forced_at.len() < world.forced.len() {
            forced_at.push(second);
        }
    }
    assert_eq!(asked_at, 50);
    assert_eq!(forced_at[0], 55, "force-quit only after 5 s of ignoring the quit request");
    assert_eq!(fake.0.borrow().asked.len(), 1, "the polite request is sent once");

    let fake = FakeApps::with(vec![app(7, Some(VIVALDI))]);
    let mut system = fake.clone();
    assert_eq!(run_close_step(&mut system, CloseStep::AskToQuit, VIVALDI, 7, 1), CloseOutcome::Sent);
    for now_there in [vec![app(7, Some("com.apple.TextEdit"))], vec![], vec![app(7, Some(CHROME))], vec![app(8, Some(VIVALDI))]] {
        fake.0.borrow_mut().apps = now_there;
        assert_eq!(run_close_step(&mut system, CloseStep::ForceQuit, VIVALDI, 7, 1), CloseOutcome::Skipped);
        assert_eq!(run_close_step(&mut system, CloseStep::AskToQuit, VIVALDI, 7, 1), CloseOutcome::Skipped);
    }
    assert!(fake.0.borrow().forced.is_empty() && fake.0.borrow().asked.len() == 1, "a reused pid is never touched");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn system_apps_leko_itself_and_non_browsers_are_never_closed() {
    let own = std::process::id() as i32;
    let mut apps = vec![
        app(2, Some("com.apple.finder")),
        app(3, Some("com.apple.dock")),
        app(4, Some("com.apple.loginwindow")),
        app(5, Some("com.apple.systemuiserver")),
        app(6, Some("com.leko.pill")),
        app(7, None),
        app(8, Some("com.google.ChromeX")),
        app(9, Some("com.google.Chrome.evil")),
        app(10, Some("com.vivaldi.Vivaldi.helper")),
        app(own, Some(CHROME)),
    ];
    for (index, name) in ["leko", "leko-daemon", "leko-voice", "leko-pill", "leko-nmh"].iter().enumerate() {
        apps.push(RunningApp { executable: Some(name.to_string()), ..app(100 + index as i32, Some(CHROME)) });
        apps.push(RunningApp { executable: Some(name.to_string()), ..app(200 + index as i32, None) });
    }
    assert!(running_browsers(&apps, own).is_empty());
    assert!(is_never_touched(2, Some("com.apple.finder"), None, own));
    assert!(is_never_touched(own, Some(CHROME), None, own));
    assert!(is_never_touched(7, None, None, own));
    assert!(!is_never_touched(8, Some("com.apple.finderX"), None, own), "exact match, not substring");

    let dir = temp("never");
    let fake = FakeApps::with(apps);
    let mut runtime = start(&dir, NOW);
    let mut system = fake.clone();
    for second in 1..=120 {
        runtime.run(&mut system, true, NOW + second * 1000, false, &mut sink());
    }
    assert!(fake.0.borrow().asked.is_empty() && fake.0.borrow().forced.is_empty());
    assert!(events_after(&config(&dir).events_path, 0).is_empty());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn startup_and_wake_grace_never_close_a_healthy_browser() {
    let mut fresh = GuardState::new(NOW - 3_600_000);
    for second in 0..60 {
        let out = fresh.tick(NOW + second * 1000, true, &[seen(VIVALDI, 7, Some(NOW - 2_000), second >= 5)]);
        assert!(out.actions.is_empty(), "a browser launched 2 s ago is never warned (second {second})");
        assert!(second >= 5 || out.entries[0].protection == BrowserProtection::StartingUp);
    }
    let launched = NOW + 100_000;
    let mut state = GuardState::new(NOW);
    assert!(state.tick(launched + 19_000, true, &[seen(VIVALDI, 8, Some(launched), false)]).actions.is_empty());
    let after = state.tick(launched + 20_000, true, &[seen(VIVALDI, 8, Some(launched), false)]);
    assert_eq!(warns(&after.actions), 1, "grace ends 20 s after launch");

    for jump in [8 * 3_600_000, -3_600_000, 31_000] {
        let mut state = GuardState::new(NOW);
        for second in 1..=100 {
            state.tick(NOW + second * 1000, true, &[seen(VIVALDI, 7, OLD, true)]);
        }
        let wake = NOW + 100_000 + jump;
        let mut actions = Vec::new();
        for second in 0..40 {
            let out = state.tick(wake + second * 1000, true, &[seen(VIVALDI, 7, OLD, second >= 10)]);
            if second == 0 {
                assert!(out.reset, "jump {jump} resets");
                assert_eq!(out.entries[0].protection, BrowserProtection::StartingUp);
            }
            actions.extend(out.actions);
        }
        assert!(actions.is_empty(), "wake with jump {jump} acted on a healthy browser: {actions:?}");
    }

    let mut state = GuardState::new(NOW);
    let mut last = Vec::new();
    for second in 1..=45 {
        last = state.tick(NOW + second * 1000, true, &[seen(VIVALDI, 7, OLD, false)]).entries;
    }
    assert_eq!(last[0].protection, BrowserProtection::Closing, "a countdown is running before the wake");
    let woke = state.tick(NOW + 85_000, true, &[seen(VIVALDI, 7, OLD, false)]);
    assert_eq!((quits(&woke.actions), warns(&woke.actions)), (0, 0), "a countdown does not survive a wake");
    assert_eq!(woke.entries[0].protection, BrowserProtection::StartingUp);
    assert!(!state.tick(NOW + 115_000, true, &[seen(VIVALDI, 7, OLD, false)]).reset, "a gap of exactly 30 s is normal");
    assert!(state.tick(NOW + 145_001, true, &[seen(VIVALDI, 7, OLD, false)]).reset, "30.001 s is a jump");
}

#[test]
fn an_enforcer_restart_resumes_the_countdown_instead_of_resetting_it() {
    let dir = temp("restart");
    let fake = FakeApps::with(vec![old_app(7, VIVALDI)]);
    let mut system = fake.clone();
    let mut first = start(&dir, NOW);
    for second in 1..=35 {
        first.run(&mut system, true, NOW + second * 1000, false, &mut sink());
    }
    drop(first);
    let mut second = start(&dir, NOW + 37_000);
    let mut asked_at = 0;
    for tick in 37..=70 {
        second.run(&mut system, true, NOW + tick * 1000, false, &mut sink());
        if asked_at == 0 && !fake.0.borrow().asked.is_empty() {
            asked_at = tick;
        }
    }
    assert_eq!(asked_at, 50, "the countdown that began at second 20 still ends at second 50");
    let warnings = events_after(&config(&dir).events_path, 0).iter().filter(|e| e.kind == GuardEventKind::Warning).count();
    assert_eq!(warnings, 1, "the restart does not warn again");

    for corrupt in [true, false] {
        let dir = temp(if corrupt { "corrupt" } else { "missing" });
        if corrupt {
            fs::write(countdown_path(&dir), b"{ not json").unwrap();
        }
        let fake = FakeApps::with(vec![old_app(7, VIVALDI)]);
        let mut system = fake.clone();
        let mut err: Vec<u8> = Vec::new();
        let mut runtime = GuardRuntime::start(config(&dir), NOW, &mut err);
        assert_eq!(!err.is_empty(), corrupt, "only a corrupt file is reported");
        for second in 1..=49 {
            runtime.run(&mut system, true, NOW + second * 1000, false, &mut sink());
        }
        assert!(fake.0.borrow().asked.is_empty(), "a fresh 30 s countdown starts, it never closes at once");
        runtime.run(&mut system, true, NOW + 50_000, false, &mut sink());
        assert_eq!(fake.0.borrow().asked.len(), 1);
        let aside = fs::read_dir(&dir).unwrap().flatten().any(|entry| entry.file_name().to_string_lossy().contains(".corrupt-"));
        assert_eq!(aside, corrupt, "the corrupt file is set aside, not overwritten");
        fs::remove_dir_all(dir).unwrap();
    }

    let path = dir.join("saved.json");
    let saved = CountdownFile { last_tick_ms: NOW, countdowns: vec![SavedCountdown { bundle_id: VIVALDI.into(), pid: 7, started_ms: NOW - 5_000 }] };
    save_countdowns(&path, &saved).unwrap();
    assert_eq!(load_countdowns(&path, NOW).file, Some(saved));
    fs::remove_dir_all(dir).unwrap();
}
