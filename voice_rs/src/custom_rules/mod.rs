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
pub use pack_change::unknown_pack;
pub use rule_create::create as create_custom;

use crate::dialog::spec;
use crate::seal_gate::rule_match::words;
use crate::seal_gate::{load_rules, unsaved_reply};
use resolve::Intent;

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
        Intent::UnknownPack => Some(unknown_pack()),
        Intent::Create(topic) if topic.trim().is_empty() => Some(spec::say("custom.ask_topic", &[])),
        Intent::ManyPacks(ids) => {
            let names: Vec<String> = ids.iter().map(|id| pack_change::pack_name(id)).collect();
            Some(spec::say("packs.many", &[("packs", &names.join(" and "))]))
        }
        _ => None,
    };
    if early.is_some() {
        return early;
    }
    let before = match load_rules(rules_path) {
        Ok(store) => store,
        Err(reply) => return Some(reply),
    };
    let mut store = before.clone();
    let (reply, changed) = match intent {
        Intent::Create(topic) => rule_create::create(&mut store, &topic, now, rules_path),
        Intent::Pack { id, verb } => pack_change::pack(&mut store, id, verb, now, rules_path),
        Intent::Rule { verb, object, explicit } => pack_change::rule(&mut store, verb, &object, explicit, now, rules_path)?,
        _ => return None,
    };
    if changed && leko_core::store::save_over(rules_path, &before, &store).is_err() {
        return Some(unsaved_reply());
    }
    Some(reply)
}

/// True when the sentence is a pack or custom rule sentence that `handle` answers, so a setup
/// turn hands it over whole instead of reading a site out of it.
pub fn claims(text: &str) -> bool {
    let said = words(text);
    matches!(
        resolve::parse(&said, resolve::verb(&said)),
        Some(Intent::Create(_) | Intent::Pack { .. } | Intent::ManyPacks(_) | Intent::UnknownPack | Intent::Rule { explicit: true, .. })
    )
}

/// Answers "list my custom rules" or "what policy packs are on" from an inspect turn, or None
/// when the sentence asks about neither.
pub fn list(text: &str, rules_path: &Path) -> Option<String> {
    list_reply::kind(&words(text)).map(|kind| list_with(kind, rules_path))
}

fn list_with(kind: ListKind, rules_path: &Path) -> String {
    match load_rules(rules_path) {
        Ok(store) => list_reply::reply(kind, &store),
        Err(reply) => reply,
    }
}
