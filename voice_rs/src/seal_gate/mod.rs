//! Spoken rule changes. Every change to an existing rule goes through core's seal gate or pass
//! functions at the real time, and a rules file that cannot be read is reported, never overwritten.

pub(crate) mod gated_change;
pub mod pass_grant;
mod pomodoro_start;
pub mod rule_match;
pub(crate) mod unlock_start;

use std::path::Path;

use leko_core::domain::ProofNow;
use leko_core::io::SystemClock;
use leko_core::models::{Pass, Penalty, Schedule, Seal, Target};
use leko_core::store::native_json::NativeStore;
use leko_core::{Clock, Moment, TechnologyManagementRule};

use crate::dialog::spec;

pub use gated_change::{Change, VOICE_SEAL_SECONDS};
use rule_match::{has_any, named_rules, words};

const DELETE: &[&str] = &["delete", "remove"];
const SEAL: &[&str] = &["seal", "lock"];
const PASS: &[&str] = &["pass", "unblock"];
const OFF: &[&str] = &["disable", "turn off", "switch off", "pause"];
const ON: &[&str] = &["enable", "turn on", "switch on", "resume"];
const NOT_BY_VOICE: &[&str] = &["edit", "unseal", "unlock"];
const START_UNLOCK: &[&str] = &["start unlock", "start unseal", "start the unlock", "start an unlock"];
const START_POMODORO: &[&str] = &["start pomodoro", "start a pomodoro", "start the pomodoro", "start my pomodoro"];

/// Loads the rules file: a missing file is an empty store, an unreadable one is an error.
/// The error is the reply to speak: the file exists but cannot be read, and is left as it is.
pub fn load_rules(rules_path: &Path) -> Result<NativeStore, String> {
    leko_core::store::atomic::load(rules_path).map_err(|_| spec::say("errors.unreadable", &[]))
}

/// The next `rule-NNN` id from the saved counter, so a deleted number is never handed out
/// again. If the counter cannot be saved it falls back to the lowest number no rule holds.
pub fn next_rule_id(store: &NativeStore, rules_path: &Path) -> String {
    let taken: Vec<String> = store.rules.iter().map(|rule| rule.id.clone()).collect();
    leko_core::store::rules_migration::allocate_rule_id(rules_path, &taken).unwrap_or_else(|_| {
        (1..)
            .map(leko_core::store::rules_migration::padded_id)
            .find(|id| !taken.contains(id))
            .unwrap_or_default()
    })
}

/// The reply when the rules file cannot be saved.
pub fn unsaved_reply() -> String {
    spec::say("errors.unsaved", &[])
}

fn now() -> Option<Moment> {
    let zone = "UTC".parse().ok()?;
    Some(SystemClock::new(zone).moment())
}

/// Runs a spoken rule change at the real time, uptime and boot. `site` is the site the sentence
/// names, if any.
pub fn run(text: &str, site: Option<String>, rules_path: &Path) -> Option<String> {
    let Some(now) = now() else {
        return Some(spec::say("errors.clock", &[]));
    };
    run_at(text, site, rules_path, &unlock_start::proof_now(&now))
}

/// Runs a spoken rule change at `at`. Only `run` calls it with the real readings; a test can pass
/// a scripted boot to stand in for a Mac restart.
pub fn run_at(text: &str, site: Option<String>, rules_path: &Path, at: &ProofNow) -> Option<String> {
    let said = words(text);
    let mut store = match load_rules(rules_path) {
        Ok(store) => store,
        Err(reply) => return Some(reply),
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
        return Some(spec::say("errors.by_voice_limits", &[]));
    } else {
        return create(&mut store, site, rules_path, &now);
    };

    let named = named_rules(&store.rules, &said, site.as_deref());
    if named.is_empty() {
        return Some(match site {
            Some(site) => spec::say("errors.no_rule_matches", &[("site", &site)]),
            None => spec::say("errors.which_rule", &[]),
        });
    }
    let Some(change) = change else {
        let replies: Vec<String> =
            named.iter().map(|&index| pass_grant::grant(&store.rules[index], rules_path, &now)).collect();
        return Some(replies.join(" "));
    };
    Some(gated(&mut store, &named, change, rules_path, at))
}

/// Sends `change` through the seal gate for each rule at these places and saves once if any changed.
fn gated(store: &mut NativeStore, named: &[usize], change: Change, rules_path: &Path, at: &ProofNow) -> String {
    let mut replies = Vec::new();
    let mut changed = false;
    for &index in named.iter().rev() {
        let proof = unlock_start::passive(&store.rules[index], rules_path, at);
        let (reply, did) = gated_change::apply(store, index, change, &at.moment, &proof);
        replies.push(reply);
        changed |= did;
    }
    replies.reverse();
    if changed && leko_core::store::atomic::save(rules_path, store).is_err() {
        return unsaved_reply();
    }
    replies.join(" ")
}

/// What may be asked of one rule by its id. Deleting is not here: it has its own question first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdChange {
    TurnOff,
    TurnOn,
    Seal,
    Pass,
    Pomodoro,
}

/// One change to the rule with this id at `at`, on the same gate, pass and Pomodoro code as the
/// spoken path. A rule that is gone is answered and nothing is saved.
pub fn by_id(rule_id: &str, what: IdChange, rules_path: &Path, at: &ProofNow) -> String {
    let mut store = match load_rules(rules_path) {
        Ok(store) => store,
        Err(reply) => return reply,
    };
    let Some(index) = store.rules.iter().position(|rule| rule.id == rule_id) else {
        return spec::say("edit.rule_gone", &[]);
    };
    match what {
        IdChange::Pass => pass_grant::grant(&store.rules[index], rules_path, &at.moment),
        IdChange::Pomodoro => pomodoro_start::start_on(&mut store, vec![index], rules_path, &at.moment),
        IdChange::TurnOff => gated(&mut store, &[index], Change::TurnOff, rules_path, at),
        IdChange::TurnOn => gated(&mut store, &[index], Change::TurnOn, rules_path, at),
        IdChange::Seal => gated(&mut store, &[index], Change::Seal, rules_path, at),
    }
}

/// "start unlock for RULE": stores the countdown or restart request for each named rule.
fn start_unlocks(store: &NativeStore, said: &[String], site: Option<String>, rules_path: &Path, at: &ProofNow) -> String {
    let named = named_rules(&store.rules, said, site.as_deref());
    if named.is_empty() {
        return spec::say("errors.which_rule", &[]);
    }
    let replies: Vec<String> = named.iter().map(|&index| unlock_start::start(&store.rules[index], rules_path, at)).collect();
    replies.join(" ")
}

/// A new rule only adds limits, so it needs no seal check. It gets the real time and an id no
/// other rule has.
fn create(store: &mut NativeStore, site: Option<String>, rules_path: &Path, now: &Moment) -> Option<String> {
    // No target named: the dialogue opens the target question itself, with its buttons.
    let site = site?;
    let id = next_rule_id(store, rules_path);
    let stamp = now.utc.to_rfc3339();
    let rule = TechnologyManagementRule {
        id,
        name: spec::say("rules.name_sites", &[("sites", &crate::dialog::block_sites::say_sites(std::slice::from_ref(&site)))]),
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
        return Some(unsaved_reply());
    }
    Some(spec::say("rules.created_site", &[("site", &site)]))
}
