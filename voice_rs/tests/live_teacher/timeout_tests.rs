//! A slow CLI, a cancelled turn, the daily cap and the failure pause, all through real turns.

use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use leko_voice::teacher::policy;
use leko_voice::teacher::restart;
use serde_json::json;

use crate::harness::{Lab, UNSUPPORTED};

/// True while a process with the id in the file `helper.pid` still runs.
fn helper_alive(lab: &Lab) -> bool {
    let pid = lab.recorded("helper.pid").trim().to_string();
    assert!(!pid.is_empty(), "the fake CLI started a helper");
    Command::new("kill").args(["-0", &pid]).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success())
}

fn wait_until_gone(lab: &Lab) -> bool {
    let end = Instant::now() + Duration::from_secs(2);
    while Instant::now() < end {
        if !helper_alive(lab) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

pub fn slow_cli_is_cut_off_at_the_live_timeout_and_queued() {
    let mut lab = Lab::new();
    assert_eq!(policy::compiled().teacher.get("live_timeout_ms").and_then(|v| v.as_integer()), Some(8000), "the shipped policy holds 8000");
    let normal = Instant::now();
    lab.say("hello there");
    let normal = normal.elapsed();
    lab.toml("live_timeout_ms = 300");
    lab.slow();
    let started = Instant::now();
    let said = lab.say(UNSUPPORTED);
    let took = started.elapsed();
    assert!(took < Duration::from_millis(300) + normal + Duration::from_millis(900), "the fallback came in {took:?} (a normal turn takes {normal:?})");
    assert!(took >= Duration::from_millis(250), "the call was given its time: {took:?}");
    assert!(!said.is_empty() && !said.starts_with("It's "), "the fallback is heard: {said:?}");
    assert!(wait_until_gone(&lab), "the helper process is gone");
    let queue = lab.queue();
    assert_eq!(queue.len(), 1, "one row added: {queue:?}");
    assert_eq!((queue[0]["kind"].as_str(), queue[0]["reason"].as_str()), (Some("failed"), Some("timeout")));
    assert_eq!(queue[0]["utterance"], UNSUPPORTED);
    assert!(!lab.dir().join("learned_playbook.toml").exists(), "nothing was learned");
}

pub fn cancelled_turn_kills_the_call_and_saves_nothing() {
    let mut lab = Lab::new();
    lab.slow();
    let cancel = AtomicBool::new(false);
    let pid_file = lab.rec.join("helper.pid");
    let started = Instant::now();
    let result = std::thread::scope(|scope| {
        scope.spawn(|| {
            // Cancel once the helper is running (at least 200 ms in), so a slow machine cannot
            // cancel before the fake CLI has started it.
            std::thread::sleep(Duration::from_millis(200));
            let end = Instant::now() + Duration::from_secs(2);
            while Instant::now() < end && std::fs::read_to_string(&pid_file).unwrap_or_default().trim().is_empty() {
                std::thread::sleep(Duration::from_millis(10));
            }
            cancel.store(true, Ordering::SeqCst);
        });
        lab.try_run(UNSUPPORTED, Some(&cancel))
    });
    assert!(result.is_err(), "a cancelled turn is an error, not a reply");
    assert!(started.elapsed() < Duration::from_secs(3), "{:?}", started.elapsed());
    assert!(wait_until_gone(&lab), "the call and its helper were killed");
    assert!(lab.queue().is_empty(), "nothing queued: {:?}", lab.queue());
    assert!(!lab.dir().join("learned_playbook.toml").exists(), "nothing learned");
    assert!(lab.thread.said.lock().unwrap().is_empty(), "nothing spoken");
    assert_eq!(lab.calls(), 1);
}

pub fn daily_cap_stops_calls_and_survives_a_restart() {
    let mut lab = Lab::new();
    lab.toml("daily_live_cap = 2");
    for text in ["what is the capital of France", "what is the capital of Spain"] {
        assert!(lab.say(text).starts_with("It's "));
    }
    assert_eq!(lab.calls(), 2);
    let capped = lab.say("what is the capital of Italy");
    assert!(!capped.starts_with("It's "), "{capped:?}");
    assert_eq!(lab.calls(), 2, "the third call was not made");
    assert_eq!(lab.queue().last().map(|r| r["reason"].clone()), Some(json!("daily cap")));
    assert_eq!(serde_json::from_str::<serde_json::Value>(&lab.file("teacher_counter.json")).unwrap()["live"], 2);
    restart(lab.dir());
    lab.say("what is the capital of Peru");
    assert_eq!(lab.calls(), 2, "the count survived the restart");
    assert_eq!(lab.queue().iter().filter(|r| r["reason"] == "daily cap").count(), 2);
}

pub fn three_failures_pause_and_a_logged_out_cli_turns_it_off() {
    let mut lab = Lab::new();
    lab.exit_code(1);
    for text in ["what is the capital of France", "what is the capital of Spain", "what is the capital of Italy"] {
        lab.say(text);
    }
    assert_eq!(lab.calls(), 3);
    lab.say("what is the capital of Peru");
    assert_eq!(lab.calls(), 3, "paused after three failures");
    assert_eq!(lab.queue().last().map(|r| r["reason"].clone()), Some(json!("paused")));

    // A logged out CLI is turned off, with no row for the turns that follow.
    let mut out = Lab::new();
    out.exit_code(1);
    out.raw_out("{\"result\":\"Not logged in. Please run /login\"}");
    out.say(UNSUPPORTED);
    assert_eq!(out.calls(), 1);
    let rows = out.queue().len();
    out.say("what is the capital of Spain");
    assert_eq!(out.calls(), 1, "no call while logged out");
    assert_eq!(out.queue().len(), rows, "a logged out CLI adds no rows");
    // A changed teacher.toml gives it another try.
    std::fs::remove_file(out.rec.join("code")).unwrap();
    out.reply(&json!({"kind": "answer", "text": "It's {local_time}.", "confidence": 0.9}));
    out.toml("# signed in again");
    assert!(out.say("what is the capital of Italy").starts_with("It's "));
    assert_eq!(out.calls(), 2);
}
