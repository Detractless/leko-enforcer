//! Spoken rule changes. Every change to an existing rule goes through core's seal gate or pass
//! functions at the real time, and a rules file that cannot be read is reported, never overwritten.

pub(crate) mod gated_change;
mod pass_grant;
mod pomodoro_start;
pub mod rule_match;
pub(crate) mod unlock_start;

use std::path::Path;

use leko_core::domain::ProofNow;
use leko_core::io::SystemClock;
use leko_core::models::{Pass, Penalty, Schedule, Seal, Target};
use leko_core::store::native_json::NativeStore;
use leko_core::{Clock, Moment, TechnologyManagementRule};

pub use gated_change::Change;
use rule_match::{has_any, named_rules, words};

/// The reply when the rules file exists but cannot be read; the file is left as it is.
pub const UNREADABLE: &str = "I couldn't read your rules file, so I left it unchanged.";
pub const UNSAVED: &str = "I couldn't save your rules file, so nothing changed.";

const DELETE: &[&str] = &["delete", "remove"];
const SEAL: &[&str] = &["seal", "lock"];
const PASS: &[&str] = &["pass", "unblock"];
const OFF: &[&str] = &["disable", "turn off", "switch off", "pause"];
const ON: &[&str] = &["enable", "turn on", "switch on", "resume"];
const NOT_BY_VOICE: &[&str] = &["edit", "unseal", "unlock"];
const START_UNLOCK: &[&str] = &["start unlock", "start unseal", "start the unlock", "start an unlock"];
const START_POMODORO: &[&str] = &["start pomodoro", "start a pomodoro", "start the pomodoro", "start my pomodoro"];

/// Loads the rules file: a missing file is an empty store, an unreadable one is an error.
pub fn load_rules(rules_path: &Path) -> Result<NativeStore, &'static str> {
    leko_core::store::atomic::load(rules_path).map_err(|_| UNREADABLE)
}

fn now() -> Option<Moment> {
    let zone = "UTC".parse().ok()?;
    Some(SystemClock::new(zone).moment())
}

/// Runs a spoken rule change at the real time, uptime and boot. `site` is the site the sentence
/// names, if any.
pub fn run(text: &str, site: Option<String>, rules_path: &Path) -> Option<String> {
    let Some(now) = now() else {
        return Some("I couldn't read the clock, so nothing changed.".to_string());
    };
    run_at(text, site, rules_path, &unlock_start::proof_now(&now))
}

/// Runs a spoken rule change at `at`. Only `run` calls it with the real readings; a test can pass
/// a scripted boot to stand in for a Mac restart.
pub fn run_at(text: &str, site: Option<String>, rules_path: &Path, at: &ProofNow) -> Option<String> {
    let said = words(text);
    let mut store = match load_rules(rules_path) {
        Ok(store) => store,
        Err(reply) => return Some(reply.to_string()),
    };
    let now = at.moment.clone();
    if has_any(&said, START_UNLOCK) {
        return Some(start_unlocks(&store, &said, site, rules_path, at));
    }
    if has_any(&said, START_POMODORO) {
        return Some(pomodoro_start::start(&mut store, &said, site, rules_path, &now));
    }
    // Custom website rules and policy packs go first, before the plain site rule fallthrough.
    if let Some(reply) = crate::custom_rules::handle(text, rules_path, &now) {
        return Some(reply);
    }
    let change = if has_any(&said, DELETE) {
        Some(Change::Delete)
    } else if has_any(&said, SEAL) {
        Some(Change::Seal)
    } else if has_any(&said, PASS) {
        None
    } else if has_any(&said, OFF) {
        Some(Change::TurnOff)
    } else if has_any(&said, ON) {
        Some(Change::TurnOn)
    } else if has_any(&said, NOT_BY_VOICE) {
        return Some("By voice I can turn a rule on or off, seal it, delete it, ask for its pass or start its countdown unlock. Other changes go through the leko app.".to_string());
    } else {
        return create(&mut store, site, rules_path, &now);
    };

    let named = named_rules(&store.rules, &said, site.as_deref());
    if named.is_empty() {
        return Some(match site {
            Some(site) => format!("No rule matches {site}, so nothing changed."),
            None => "Which rule? Say its site or its name. Nothing changed.".to_string(),
        });
    }
    let Some(change) = change else {
        let replies: Vec<String> =
            named.iter().map(|&index| pass_grant::grant(&store.rules[index], rules_path, &now)).collect();
        return Some(replies.join(" "));
    };
    let mut replies = Vec::new();
    let mut changed = false;
    for &index in named.iter().rev() {
        let proof = unlock_start::passive(&store.rules[index], rules_path, at);
        let (reply, did) = gated_change::apply(&mut store, index, change, &now, &proof);
        replies.push(reply);
        changed |= did;
    }
    replies.reverse();
    if changed && leko_core::store::atomic::save(rules_path, &store).is_err() {
        return Some(UNSAVED.to_string());
    }
    Some(replies.join(" "))
}

/// "start unlock for RULE": stores the countdown or restart request for each named rule.
fn start_unlocks(store: &NativeStore, said: &[String], site: Option<String>, rules_path: &Path, at: &ProofNow) -> String {
    let named = named_rules(&store.rules, said, site.as_deref());
    if named.is_empty() {
        return "Which rule? Say its site or its name. Nothing changed.".to_string();
    }
    let replies: Vec<String> = named.iter().map(|&index| unlock_start::start(&store.rules[index], rules_path, at)).collect();
    replies.join(" ")
}

/// A new rule only adds limits, so it needs no seal check. It gets the real time and an id no
/// other rule has.
fn create(store: &mut NativeStore, site: Option<String>, rules_path: &Path, now: &Moment) -> Option<String> {
    let Some(site) = site else {
        return Some(crate::dialog::actions::ASK_TARGET.to_string());
    };
    let mut number = store.rules.len() + 1;
    while store.rules.iter().any(|rule| rule.id == format!("rule-{number}")) {
        number += 1;
    }
    let stamp = now.utc.to_rfc3339();
    let rule = TechnologyManagementRule {
        id: format!("rule-{number}"),
        name: format!("Block {site}"),
        enabled: true,
        target: Target::SpecificWebsites { sites: vec![site.clone()] },
        schedule: Schedule::default(),
        penalty: Some(Penalty::ForceClosePenalty),
        pass: Pass::NoPass,
        seal: Seal::NoSeal,
        created_at: stamp.clone(),
        updated_at: stamp,
    };
    rule.validate().ok()?;
    store.rules.push(rule);
    if leko_core::store::atomic::save(rules_path, store).is_err() {
        return Some(UNSAVED.to_string());
    }
    Some(format!("Created a rule blocking {site}."))
}
