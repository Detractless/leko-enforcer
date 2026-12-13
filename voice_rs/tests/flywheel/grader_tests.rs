//! The grader: it promotes, replaces or overrides, runs only between turns, and adds one stamped
//! flywheel row for each item it grades.

use std::process::Command;
use std::time::{Duration, Instant};

use leko_voice::playbook::entry::Status;
use leko_voice::teacher::flywheel::flywheel_rows::{ROUTER_FILE, TALKING_FILE};
use leko_voice::teacher::flywheel::{enqueue, grader, learn};
use leko_voice::teacher::live_state::counter_file::snapshot;
use leko_voice::teacher::live_state::session::of;
use leko_voice::teacher::turn_guard;
use serde_json::{json, Value};

use crate::harness::{Lab, UNSUPPORTED};
use crate::scripted_thread::{site_rule, Thread};

const SAYING: &str = "zorp the video site for me";

fn route(confidence: f64) -> Value {
    json!({"kind": "route", "label": "change_state", "sub_label": "", "sentence": "Turn off YouTube.", "confidence": confidence})
}

fn answer(text: &str) -> Value {
    json!({"kind": "answer", "text": text, "confidence": 0.9})
}

fn status(lab: &Lab, sentence: &str) -> Option<Status> {
    learn::entry(lab.dir(), &learn::id_for(sentence)).map(|e| e.status)
}

fn wait_for(what: &str, ready: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(5);
    while !ready() {
        assert!(Instant::now() < end, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(25));
    }
}

fn alive(pid: &str) -> bool {
    Command::new("kill").args(["-0", pid]).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success())
}

pub fn grader_promotes_replaces_or_overrides_and_runs_only_between_turns() {
    // Promote, through the real wiring: an unsure route waits pending, and the idle wait after
    // the turn hands the queue to the grader, which agrees with it.
    let mut lab = Lab::new();
    lab.thread = Thread::with(vec![site_rule("yt", "Block YouTube", &["youtube.com"], true)]);
    lab.toml("grader_idle_ms = 400");
    lab.reply(&route(0.5));
    lab.say(SAYING);
    assert_eq!(status(&lab, SAYING), Some(Status::Pending));
    assert_eq!(lab.calls(), 1, "the grader waits for the idle time");
    lab.reply(&route(0.95));
    wait_for("the idle grader", || status(&lab, SAYING) == Some(Status::Live));
    assert_eq!(lab.calls(), 2, "the grader asked once");
    assert_eq!(lab.rows_of(ROUTER_FILE).len(), 1);
    assert!(lab.thread.saved()[0].enabled, "grading a sentence never acts on it");

    // Replace: a rejected entry gets the grader's answer.
    let mut lab = Lab::new();
    lab.say(UNSUPPORTED);
    let id = learn::id_for(UNSUPPORTED);
    assert!(learn::set_status(lab.dir(), &id, Status::Rejected));
    enqueue(lab.dir(), "regrade", "thumbs_down", UNSUPPORTED, 1, &[("entry_id", json!(id))]);
    lab.reply(&answer("It's {local_day}."));
    grader::drain(lab.dir());
    let entry = learn::entry(lab.dir(), &id).unwrap();
    assert_eq!((entry.status, entry.templates), (Status::Live, vec!["It's {local_day}.".to_string()]));
    assert!(entry.extra.get("priority").and_then(|v| v.as_bool()) == Some(true), "a regraded entry is kept first");

    // Override: a rated down local reply gets a pending entry, which waits for the promotion path.
    let mut lab = Lab::new();
    let heard = lab.say("what time is it");
    enqueue(lab.dir(), "rated_down", "thumbs_down", "what time is it", 1, &[("reply", json!(heard))]);
    lab.reply(&answer("It's {local_time} now."));
    grader::drain(lab.dir());
    assert_eq!(status(&lab, "what time is it"), Some(Status::Pending));
    assert!(!lab.playbook().contains("priority"), "{}", lab.playbook());

    // Between turns: a turn that starts cuts the grader's call, and the item stays queued.
    let lab = Lab::new();
    enqueue(lab.dir(), "failed", "timeout", UNSUPPORTED, 1, &[]);
    lab.slow();
    let dir = lab.dir().to_path_buf();
    let worker = std::thread::spawn(move || grader::drain(&dir));
    wait_for("the grader's call", || lab.calls() == 1 && !lab.recorded("helper.pid").trim().is_empty());
    let started = Instant::now();
    let guard = turn_guard(&lab.log).expect("a turn starts");
    worker.join().unwrap();
    assert!(started.elapsed() < Duration::from_secs(5), "the call was cut: {:?}", started.elapsed());
    let pid = lab.recorded("helper.pid").trim().to_string();
    wait_for("the helper to die", || !alive(&pid));
    assert_eq!(snapshot(lab.dir()).queue_done, 0, "the item stays queued");
    assert!(lab.rows_of(TALKING_FILE).is_empty() && lab.rows_of(ROUTER_FILE).is_empty());
    // While the turn is open the grader does not start.
    grader::drain(lab.dir());
    assert_eq!(lab.calls(), 1, "no call during a turn");
    drop(guard);
    assert!(of(lab.dir()).ready().is_some());
}

/// AC-006: "a skip verdict writes no playbook entry"
pub fn skip_verdict_writes_no_playbook_entry() {
    let lab = Lab::new();
    enqueue(lab.dir(), "rated_down", "thumbs_down", SAYING, 1, &[("reply", json!("An app.")), ("note", json!("the button was hidden"))]);
    lab.reply(&json!({"kind": "skip", "reason": "a screen bug, not a phrase"}));
    grader::drain(lab.dir());
    assert!(!lab.dir().join("learned_playbook.toml").exists(), "a skip makes no entry");
    let talking = lab.rows_of(TALKING_FILE);
    assert_eq!(talking.len(), 1, "one flywheel row: {talking:?}");
    assert_eq!(talking[0]["skip"], "a screen bug, not a phrase");
    assert!(talking[0]["reply"].is_null() && lab.rows_of(ROUTER_FILE).is_empty());
    assert!(lab.recorded("stdin").contains("\"kind\":\"skip\""), "the grader is told it may skip");
    assert_eq!(snapshot(lab.dir()).queue_done, 1);

    // A kind the grader does not know is treated as a skip and logged.
    enqueue(lab.dir(), "rated_down", "thumbs_down", UNSUPPORTED, 2, &[("reply", json!("x"))]);
    lab.reply(&json!({"kind": "dance"}));
    grader::drain(lab.dir());
    assert!(!lab.dir().join("learned_playbook.toml").exists());
    let talking = lab.rows_of(TALKING_FILE);
    assert_eq!(talking.len(), 2);
    assert!(talking[1]["skip"].as_str().is_some_and(|reason| reason.contains("kind")), "{talking:?}");
    assert_eq!(snapshot(lab.dir()).queue_done, 2);
}

/// AC-007: "a graded thumbs down is saved pending and never answers"
pub fn graded_thumbs_down_is_saved_pending_and_never_answers() {
    let mut lab = Lab::new();
    enqueue(lab.dir(), "rated_down", "thumbs_down", UNSUPPORTED, 1, &[("reply", json!("An app."))]);
    lab.reply(&answer("It's {local_time} now."));
    grader::drain(lab.dir());
    assert_eq!(status(&lab, UNSUPPORTED), Some(Status::Pending));
    let entry = learn::entry(lab.dir(), &learn::id_for(UNSUPPORTED)).unwrap();
    assert!(entry.extra.get("priority").is_none(), "never priority");
    assert!(entry.extra.get("abstain").is_none());

    // A pending entry never answers: the Teacher is asked, and its own reply is spoken.
    lab.reply(&answer("It's {local_day}."));
    let before = lab.calls();
    let spoken = lab.say(UNSUPPORTED);
    assert_eq!(lab.calls(), before + 1, "the CLI was asked, nothing local answered");
    assert!(!spoken.contains("now"), "the pending text was not spoken: {spoken}");

    // A guess to abstain from a thumbs down is never saved.
    let sentence = "tell me something about the weather today";
    enqueue(lab.dir(), "rated_down", "thumbs_down", sentence, 2, &[("reply", json!("x"))]);
    lab.reply(&json!({"kind": "abstain"}));
    grader::drain(lab.dir());
    assert_eq!(status(&lab, sentence), None, "no abstain entry from a thumbs down");
}

pub fn each_graded_item_adds_one_version_stamped_flywheel_row() {
    let lab = Lab::new();
    let settings = of(lab.dir()).ready().unwrap().0;
    let stamped = |row: &Value, sentence: &str| {
        for key in ["v", "ts_ms", "entry_id", "sentence", "spec_version", "hashes", "backend", "model"] {
            assert!(row.get(key).is_some_and(|v| !v.is_null()), "{key} in {row}");
        }
        assert_eq!(row["v"], 1);
        assert_eq!(row["sentence"], sentence);
        assert_eq!(row["entry_id"], learn::id_for(sentence).as_str());
        assert_eq!((row["backend"].as_str(), row["model"].as_str()), (Some(settings.backend.as_str()), Some(settings.grader_model.as_str())));
        assert!(row["hashes"].as_object().is_some_and(|h| !h.is_empty()));
    };

    // A route goes to the router file.
    enqueue(lab.dir(), "pending_route", "unsure", SAYING, 1, &[]);
    lab.reply(&route(0.95));
    grader::drain(lab.dir());
    let (router, talking) = (lab.rows_of(ROUTER_FILE), lab.rows_of(TALKING_FILE));
    assert_eq!((router.len(), talking.len()), (1, 0));
    stamped(&router[0], SAYING);
    assert_eq!((router[0]["label"].as_str(), router[0]["understood"].as_str()), (Some("change_state"), Some("Turn off YouTube.")));

    // An answer goes to the talking file.
    enqueue(lab.dir(), "failed", "timeout", UNSUPPORTED, 2, &[]);
    lab.reply(&answer("It's {local_time}."));
    grader::drain(lab.dir());
    let talking = lab.rows_of(TALKING_FILE);
    assert_eq!((lab.rows_of(ROUTER_FILE).len(), talking.len()), (1, 1));
    stamped(&talking[0], UNSUPPORTED);
    assert_eq!(talking[0]["reply"], "It's {local_time}.");

    // An abstain also goes to the talking file, with no reply.
    let sentence = "tell me something about the weather today";
    enqueue(lab.dir(), "failed", "timeout", sentence, 3, &[]);
    lab.reply(&json!({"kind": "abstain"}));
    grader::drain(lab.dir());
    let talking = lab.rows_of(TALKING_FILE);
    assert_eq!(talking.len(), 2);
    stamped(&talking[1], sentence);
    assert!(talking[1]["reply"].is_null());

    // A reply that is not the agreed json adds no row, and the item is still passed over.
    enqueue(lab.dir(), "failed", "timeout", "what is the capital of Spain", 4, &[]);
    lab.raw_out("not json at all");
    grader::drain(lab.dir());
    assert_eq!((lab.rows_of(ROUTER_FILE).len(), lab.rows_of(TALKING_FILE).len()), (1, 2));
    assert_eq!(snapshot(lab.dir()).queue_done, 4, "four items graded or passed over");
    assert_eq!(lab.calls(), 4);
    grader::drain(lab.dir());
    assert_eq!(lab.calls(), 4, "an item is graded once");
}
