//! A route from the Teacher: a confident one goes through the real dispatch, an unsure one is
//! saved pending, and a sealed rule stays blocked.

use leko_core::models::Seal;
use leko_voice::playbook::entry::Status;
use leko_voice::teacher::flywheel::learn;
use serde_json::{json, Value};

use crate::harness::Lab;
use crate::scripted_thread::{site_rule, Thread};

const SAYING: &str = "zorp the video site for me";

fn route(label: &str, confidence: f64) -> Value {
    json!({"kind": "route", "label": label, "sub_label": "", "sentence": "Turn off YouTube.", "confidence": confidence})
}

fn lab_with(seal: Seal) -> Lab {
    let mut lab = Lab::new();
    let mut rule = site_rule("yt", "Block YouTube", &["youtube.com"], true);
    rule.seal = seal;
    lab.thread = Thread::with(vec![rule]);
    lab
}

pub fn confident_route_runs_the_real_handler_and_a_sealed_rule_stays_blocked() {
    // At 0.85 the route runs through the same dispatch a spoken request does.
    let mut open = lab_with(Seal::NoSeal);
    open.reply(&route("change_state", 0.85));
    open.say(SAYING);
    assert_eq!(open.calls(), 1);
    assert!(!open.thread.saved()[0].enabled, "the rule was turned off by the real handler");
    assert!(open.queue().is_empty(), "{:?}", open.queue());
    let id = learn::id_for(SAYING);
    assert_eq!(learn::entry(open.dir(), &id).map(|e| e.status), Some(Status::Live), "a route that worked is saved live");

    // A sealed rule is refused exactly as a spoken request would be, and nothing is learned.
    let mut sealed = lab_with(Seal::CountdownSeal { wait_seconds: 600, unseal_requested_at: None });
    sealed.reply(&route("change_state", 0.95));
    let said = sealed.say(SAYING);
    assert!(!said.is_empty());
    assert!(sealed.thread.saved()[0].enabled, "a sealed rule stays blocked");
    assert!(sealed.queue().iter().any(|r| r["kind"] == "failed" && r["reason"] == "route did nothing"), "{:?}", sealed.queue());
    assert!(learn::entry(sealed.dir(), &id).is_none());

    // A label outside the router's set is dropped.
    let mut odd = lab_with(Seal::NoSeal);
    odd.reply(&route("delete_everything", 0.99));
    odd.say(SAYING);
    assert!(odd.thread.saved()[0].enabled, "an unknown label does nothing");
    assert!(odd.queue().iter().any(|r| r["kind"] == "failed"), "{:?}", odd.queue());
    assert!(odd.playbook().is_empty());
}

pub fn unsure_route_is_saved_pending_and_not_acted_on() {
    let mut lab = lab_with(Seal::NoSeal);
    lab.reply(&route("change_state", 0.5));
    lab.say(SAYING);
    assert!(lab.thread.saved()[0].enabled, "nothing was acted on");
    let id = learn::id_for(SAYING);
    assert_eq!(learn::entry(lab.dir(), &id).map(|e| e.status), Some(Status::Pending), "saved pending");
    let queue = lab.queue();
    assert_eq!(queue.len(), 1, "{queue:?}");
    assert_eq!((queue[0]["kind"].as_str(), queue[0]["entry_id"].as_str()), (Some("pending_route"), Some(id.as_str())));
    // A pending entry is not served: the same words ask the Teacher again.
    lab.say(SAYING);
    assert_eq!(lab.calls(), 2);
    assert!(lab.thread.saved()[0].enabled);
}
