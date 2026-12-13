//! The live setup snapshot: rules with their seals, schedules, passes and unlocks, the installed
//! and running apps, a fast cached read and a changed rules file seen at once.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;

use leko_core::domain::seal_eval::start_unseal;
use leko_core::domain::{pack_rule, ProofNow};
use leko_core::models::{policy_pack, Pass, PassCap, PassLength, PassRequirement, Seal, Target, TimeBasedSchedule};
use leko_core::services::pass_state;
use leko_core::store::proof_state::{load_proof_state, proof_state_path, save_proof_state};
use leko_voice::dialog::setup::running_apps::{FixedRunning, RunningApps};
use leko_voice::dialog::setup::{snapshot, AppCatalog};

use crate::{at, make_app, save_rules, site_rule, start_now, timed, Thread, COUNTDOWN, START};

/// A running-apps provider that counts how often it is asked.
struct Counted(AtomicUsize);
impl RunningApps for Counted {
    fn running_paths(&self) -> Vec<PathBuf> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Vec::new()
    }
}

fn later(secs: u64) -> ProofNow {
    let mut now = start_now();
    now.moment.utc += chrono::Duration::seconds(secs as i64);
    now.uptime_ms += secs * 1000;
    now
}

/// AC-001: "the snapshot holds rules seals schedules passes unlocks and apps"
#[test]
fn the_snapshot_holds_rules_seals_schedules_passes_unlocks_and_apps() {
    let thread = Thread::open();
    let shorts = timed(site_rule("yt", "Block YouTube", &["youtube.com", "youtube.com/shorts"], COUNTDOWN), 0, 3600);
    let mut steam = site_rule("steam", "Block the Steam app", &[], Seal::RestartSeal);
    steam.target = Target::SpecificApps { apps: vec!["com.valvesoftware.steam".into()] };
    let mut social = pack_rule("social_media", policy_pack("social_media").unwrap().spoken, START);
    social.enabled = true;
    let mut gossip = site_rule("gossip", "No gossip", &[], Seal::NoSeal);
    gossip.target = Target::CustomWebsiteRule { text: "anything about celebrity gossip".into(), yes_description: None, no_description: None };
    gossip.enabled = false;
    let mut reddit = site_rule("rd", "Block Reddit", &["reddit.com"], Seal::NoSeal);
    reddit.pass = Pass::EarnPass {
        requirement: PassRequirement::MentalPass,
        length: PassLength::TimedPass { minutes: 15 },
        cap: PassCap::UnlimitedPasses,
    };
    save_rules(&thread.rules, vec![shorts.clone(), steam, social, gossip, reddit.clone()]);

    // A countdown unlock started at START and a pass earned at START.
    let proof_path = proof_state_path(&thread.rules);
    let mut proof = load_proof_state(&proof_path).unwrap_or_default();
    start_unseal(&mut proof, "yt", &shorts.seal, &start_now());
    save_proof_state(&proof_path, &proof).unwrap();
    let pass_path = pass_state::state_path(&thread.rules);
    let mut passes = pass_state::load(&pass_path).unwrap_or_default();
    pass_state::record(&mut passes, &reddit, &start_now().moment, "window".into()).unwrap();
    pass_state::save(&pass_path, &passes).unwrap();

    let steam_app = make_app(&thread.apps_dir, "Steam", "com.valvesoftware.steam");
    std::fs::create_dir_all(thread.apps_dir.join("Utilities")).unwrap();
    make_app(&thread.apps_dir.join("Utilities"), "Discord", "com.hnc.Discord");
    let catalog = AppCatalog::new(vec![thread.apps_dir.clone()], Arc::new(FixedRunning(vec![steam_app])));
    catalog.refresh();

    let now = later(120);
    let snap = snapshot(&thread.rules, &catalog, &now);
    assert!(!snap.unreadable);
    assert_eq!(snap.rules.len(), 5, "every rule is in the snapshot");
    let yt = snap.rule("yt").unwrap();
    assert_eq!((yt.name.as_str(), yt.enabled, yt.kind), ("Block YouTube", true, "websites"));
    assert_eq!(yt.sites, vec!["youtube.com"]);
    assert_eq!(yt.sections, vec!["youtube.com/shorts"]);
    assert_eq!((yt.schedule_kind, yt.ends_at), ("one_time", Some(crate::time(&at(3600)))));
    assert!(yt.active_now);
    assert_eq!((yt.seal_kind, yt.sealed_now), ("countdown seal", true));
    assert_eq!(yt.unlock_left_secs, Some(480), "the running unlock has 8 minutes left");

    let steam = snap.rule("steam").unwrap();
    assert_eq!((steam.kind, steam.apps.clone()), ("apps", vec!["com.valvesoftware.steam".to_string()]));
    assert_eq!((steam.schedule_kind, steam.seal_kind, steam.sealed_now), ("always", "restart seal", true));
    let pack = snap.rule("pack-social_media").unwrap();
    assert_eq!((pack.kind, pack.pack.as_deref()), ("pack", Some("social_media")));
    let gossip = snap.rule("gossip").unwrap();
    assert_eq!((gossip.kind, gossip.enabled), ("custom", false));
    assert_eq!(gossip.custom.as_deref(), Some("anything about celebrity gossip"));
    let reddit = snap.rule("rd").unwrap();
    assert_eq!(reddit.pass_ends, Some(crate::time(&at(900))), "the pass ends 15 minutes after it was earned");
    assert_eq!((reddit.seal_kind, reddit.sealed_now), ("no seal", false));

    let mut apps: Vec<(String, String, bool)> = snap.apps.iter().map(|a| (a.name.clone(), a.bundle_id.clone(), a.running)).collect();
    apps.sort();
    assert_eq!(
        apps,
        vec![("Discord".into(), "com.hnc.Discord".into(), false), ("Steam".into(), "com.valvesoftware.steam".into(), true)],
        "apps one folder deep are found, with which are running"
    );

    // After the unlock finishes and the pass ends, the snapshot says so.
    let done = snapshot(&thread.rules, &catalog, &later(1000));
    assert_eq!(done.rule("yt").unwrap().unlock_left_secs, None);
    assert!(!done.rule("yt").unwrap().sealed_now, "a finished unlock is not sealed");
    assert_eq!(done.rule("rd").unwrap().pass_ends, None, "an ended pass is gone");
    let past = snapshot(&thread.rules, &catalog, &later(4000));
    assert!(!past.rule("yt").unwrap().active_now, "a one time block that ended is not active");
    assert!(matches!(past.rule("yt").unwrap().rule.schedule.time_based, TimeBasedSchedule::OneTimeSchedule { .. }));
    println!("the snapshot holds rules seals schedules passes unlocks and apps: ok");
}

/// AC-002: "a turn gets the snapshot in under one millisecond and sees a changed rules file"
#[test]
fn a_turn_gets_the_snapshot_in_under_one_millisecond_and_sees_a_changed_rules_file() {
    let mut thread = Thread::open();
    let rules: Vec<_> = (0..50).map(|i| site_rule(&format!("r{i}"), &format!("Block site {i}"), &[&format!("site{i}.example")], COUNTDOWN)).collect();
    save_rules(&thread.rules, rules.clone());
    for i in 0..300 {
        make_app(&thread.apps_dir, &format!("App {i}"), &format!("com.example.app{i}"));
    }
    let running = Arc::new(Counted(AtomicUsize::new(0)));
    let catalog = AppCatalog::new(vec![thread.apps_dir.clone()], running.clone());
    catalog.refresh();
    assert_eq!(catalog.apps().len(), 300);
    assert_eq!(running.0.load(Ordering::SeqCst), 1, "one refresh asks for the running apps once");

    let now = start_now();
    snapshot(&thread.rules, &catalog, &now);
    let mut times: Vec<f64> = (0..200)
        .map(|_| {
            let started = Instant::now();
            let snap = snapshot(&thread.rules, &catalog, &now);
            let took = started.elapsed().as_secs_f64() * 1000.0;
            assert_eq!((snap.rules.len(), snap.apps.len()), (50, 300));
            took
        })
        .collect();
    times.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let median = times[100];
    println!("snapshot median over 200 calls on 50 rules and 300 apps: {median:.4} ms (release: {})", !cfg!(debug_assertions));
    let limit = if cfg!(debug_assertions) { 20.0 } else { 1.0 };
    assert!(median < limit, "median {median:.4} ms is over {limit} ms");
    assert_eq!(running.0.load(Ordering::SeqCst), 1, "a snapshot read never asks for running apps or rescans");

    // Turns read the snapshot without a rescan, and a changed rules file shows in the next turn.
    thread.ctx.apps = catalog.clone();
    let first = thread.say("What rules do I have?");
    assert!(first.starts_with("You have 50 rules and 50 on"), "{first}");
    let mut more = rules;
    more.push(site_rule("r50", "Block site 50", &["site50.example"], Seal::NoSeal));
    save_rules(&thread.rules, more);
    let second = thread.say("What rules do I have?");
    assert!(second.starts_with("You have 51 rules and 51 on"), "the changed file is seen: {second}");
    assert_eq!(snapshot(&thread.rules, &catalog, &now).rules.len(), 51);
    assert_eq!(running.0.load(Ordering::SeqCst), 1, "turns never rescan the apps");
    println!("a turn gets the snapshot in under one millisecond and sees a changed rules file: ok");
}
