//! Follow ups on an applied block go through core's edit gate.

use crate::scripted_router::Thread;
use leko_core::models::Seal;

fn applied_block() -> Thread {
    let mut thread = Thread::open();
    thread.say("I want to block something");
    thread.say("YouTube Shorts for two hours");
    thread.say("Add Reddit too");
    assert!(thread.say("yes").starts_with("Done. Blocking YouTube Shorts and Reddit for 2 hours"));
    thread
}

fn seal(thread: &Thread) {
    let mut store = leko_core::store::atomic::load(&thread.rules).unwrap();
    store.rules[0].seal = Seal::CountdownSeal { wait_seconds: 3600, unseal_requested_at: None };
    leko_core::store::atomic::save(&thread.rules, &store).unwrap();
}

fn minutes_and_sites(thread: &Thread) -> (i64, usize) {
    let rule = leko_core::store::atomic::load(&thread.rules).unwrap().rules.remove(0);
    let schedule = serde_json::to_value(&rule.schedule.time_based).unwrap();
    let at = |key: &str| chrono_seconds(schedule[key].as_str().unwrap());
    let sites = serde_json::to_value(&rule.target).unwrap()["sites"].as_array().unwrap().len();
    ((at("end_at") - at("start_at")) / 60, sites)
}

/// Seconds since the epoch of an RFC 3339 time, read through core's own parser.
fn chrono_seconds(text: &str) -> i64 {
    leko_core::Moment::parse(text, "UTC".parse().unwrap()).unwrap().utc.timestamp()
}

/// "follow ups that loosen a sealed block are refused and tightening is allowed"
#[test]
fn follow_ups_that_loosen_a_sealed_block_are_refused_and_tightening_is_allowed() {
    let mut thread = applied_block();
    assert_eq!(minutes_and_sites(&thread), (120, 2));
    seal(&thread);
    let sealed_bytes = std::fs::read(&thread.rules).unwrap();

    for (said, verb) in [("Actually make it one hour", "shortening"), ("Remove Reddit", "removing sites from"), ("Turn it off", "turning off")] {
        let reply = thread.say(said);
        assert!(reply.starts_with(&format!("The seal blocks {verb}")), "{said}: {reply}");
        assert_eq!(std::fs::read(&thread.rules).unwrap(), sealed_bytes, "{said}: a refusal changes nothing");
    }
    assert_eq!(thread.draft().minutes, Some(120), "the thread still shows the sealed length");

    // Tightening is allowed while sealed, and the seal stays.
    assert!(thread.say("Make it four hours").starts_with("Done. Blocking YouTube Shorts and Reddit for 4 hours"));
    assert_eq!(minutes_and_sites(&thread), (240, 2));
    assert!(thread.say("Add Twitch too").starts_with("Done."));
    assert_eq!(minutes_and_sites(&thread), (240, 3));
    let store = leko_core::store::atomic::load(&thread.rules).unwrap();
    assert!(matches!(store.rules[0].seal, Seal::CountdownSeal { .. }), "the seal is kept");

    // Loosening again is still refused, from the new length.
    assert!(thread.say("Actually make it two hours").starts_with("The seal blocks shortening"));
    assert_eq!(minutes_and_sites(&thread), (240, 3));

    // An unsealed block can be loosened: the gate lets it through.
    let mut open = applied_block();
    assert!(open.say("Actually make it one hour").starts_with("Done. Blocking YouTube Shorts and Reddit for 1 hour"));
    assert_eq!(minutes_and_sites(&open), (60, 2));
    println!("follow ups that loosen a sealed block are refused and tightening is allowed: ok");
}
