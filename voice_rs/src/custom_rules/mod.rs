//! Spoken custom website rules and policy packs, caught inside today's change and inspect turns
//! before the plain site rule fallthrough. Every weakening change goes through core's seal
//! checks, saves use core's atomic save, and an unreadable rules file is never written.

mod list_reply;
mod pack_change;
mod resolve;
mod rule_create;

use std::path::{Path, PathBuf};

use leko_core::Moment;

pub use list_reply::ListKind;
pub use pack_change::UNKNOWN_PACK;
pub use rule_create::ASK_TOPIC;

use crate::seal_gate::rule_match::words;
use crate::seal_gate::{load_rules, UNREADABLE, UNSAVED};
use resolve::Intent;

/// The reply when a sentence tries to change the adult content or streaming filter.
pub const HARD_SAFETY: &str = "The adult content and streaming filters always stay on, so nothing changed.";

/// The rules file the daemon reads: `LEKO_RULES_PATH`, else core's `rules_path_in` for the
/// pill config folder.
pub fn shared_rules_path() -> PathBuf {
    std::env::var_os("LEKO_RULES_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|| leko_core::store::rules_path_in(&leko_core::store::default_pill_config_dir()))
}

/// Answers a custom rule or pack sentence from a change turn, or None when the sentence is not
/// one so the plain rule commands can answer it. `now` is the real time used for seal checks
/// and timestamps.
pub fn handle(text: &str, rules_path: &Path, now: &Moment) -> Option<String> {
    let said = words(text);
    let verb = resolve::verb(&said);
    if verb.is_none() && list_reply::is_asking(&said) {
        if let Some(kind) = list_reply::kind(&said) {
            return Some(list_with(kind, rules_path));
        }
    }
    let intent = resolve::parse(&said, verb)?;
    let early = match &intent {
        Intent::HardSafety => Some(HARD_SAFETY.to_string()),
        Intent::UnknownPack => Some(UNKNOWN_PACK.to_string()),
        Intent::Create(topic) if topic.trim().is_empty() => Some(ASK_TOPIC.to_string()),
        Intent::ManyPacks(ids) => {
            let names: Vec<String> = ids.iter().map(|id| pack_change::pack_name(id)).collect();
            Some(format!("I heard {}. Please name one pack at a time.", names.join(" and ")))
        }
        _ => None,
    };
    if early.is_some() {
        return early;
    }
    let mut store = match load_rules(rules_path) {
        Ok(store) => store,
        Err(reply) => return Some(reply.to_string()),
    };
    let (reply, changed) = match intent {
        Intent::Create(topic) => rule_create::create(&mut store, &topic, now),
        Intent::Pack { id, verb } => pack_change::pack(&mut store, id, verb, now),
        Intent::Rule { verb, object, explicit } => pack_change::rule(&mut store, verb, &object, explicit, now)?,
        _ => return None,
    };
    if changed && leko_core::store::atomic::save(rules_path, &store).is_err() {
        return Some(UNSAVED.to_string());
    }
    Some(reply)
}

/// Answers "list my custom rules" or "what policy packs are on" from an inspect turn, or None
/// when the sentence asks about neither.
pub fn list(text: &str, rules_path: &Path) -> Option<String> {
    list_reply::kind(&words(text)).map(|kind| list_with(kind, rules_path))
}

fn list_with(kind: ListKind, rules_path: &Path) -> String {
    match load_rules(rules_path) {
        Ok(store) => list_reply::reply(kind, &store),
        Err(_) => UNREADABLE.to_string(),
    }
}
