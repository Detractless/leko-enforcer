//! Turns packs and custom website rules on, off or removes them, only through core's seal
//! checks: packs through `change_pack`, custom rules through `allow_edit`.

use leko_core::domain::{
    allow_edit, change_pack, ChangeDirection, EditDecision, PackChange, PackMoment, PackOutcome, ProposedEdit, SealProof,
};
use leko_core::models::{policy_pack, PackKind, QueuedEdit, Seal, Target};
use std::collections::BTreeMap;
use std::path::Path;

use leko_core::store::native_json::NativeStore;
use leko_core::{Moment, TechnologyManagementRule};

use super::resolve::Verb;
use crate::seal_gate::rule_match::{has_any, words};
use crate::seal_gate::unlock_start::{passive, proof_now};

/// The reply when a sentence names a pack outside the catalog.
pub const UNKNOWN_PACK: &str = "I don't know a pack by that name, so nothing changed.";
const UNKNOWN_RULE: &str = "I couldn't find that custom rule, so nothing changed.";
const NAME_WORDS: usize = 4;

/// "the social media pack" for a pack id.
pub fn pack_name(id: &str) -> String {
    format!("the {} pack", policy_pack(id).map_or("unknown", |pack| pack.spoken))
}

fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

fn doing(change: PackChange) -> &'static str {
    match change {
        PackChange::TurnOn => "turning on",
        PackChange::TurnOff => "turning off",
        PackChange::Remove => "removing",
    }
}

/// Applies a spoken verb to one pack. Returns the reply and whether the rules list changed.
pub fn pack(store: &mut NativeStore, id: &'static str, verb: Verb, now: &Moment, rules_path: &Path) -> (String, bool) {
    let Some(kind) = policy_pack(id).map(|pack| pack.kind) else { return (UNKNOWN_PACK.to_string(), false) };
    let name = pack_name(id);
    let change = match (kind, verb) {
        (PackKind::Allow, Verb::Block) => {
            return (format!("{} only lets sites through. Say turn it on or off.", capital(&name)), false)
        }
        (_, Verb::Remove) => PackChange::Remove,
        (_, Verb::Off) | (PackKind::Block, Verb::Allow) => PackChange::TurnOff,
        _ => PackChange::TurnOn,
    };
    let timestamp = now.utc.to_rfc3339();
    // Each rule gets its own passive proof, so a countdown that is ready opens only its own rule.
    let at_proof = proof_now(now);
    let proofs: BTreeMap<String, SealProof> =
        store.rules.iter().map(|rule| (rule.id.clone(), passive(rule, rules_path, &at_proof))).collect();
    let at = PackMoment { moment: now, proof: &SealProof::default(), timestamp: &timestamp, rule_proofs: Some(&proofs) };
    let outcome = change_pack(&mut store.rules, id, change, &at);
    let changed = matches!(
        outcome,
        PackOutcome::TurnedOn | PackOutcome::TurnedOff | PackOutcome::Removed | PackOutcome::Queued { .. }
    );
    let reply = match outcome {
        PackOutcome::TurnedOn => format!("{} is now on.", capital(&name)),
        PackOutcome::TurnedOff => format!("{} is now off.", capital(&name)),
        PackOutcome::Removed => format!("Removed {name}."),
        PackOutcome::Queued { .. } => format!("Queued {} {name}. It waits for the seal's delay.", doing(change)),
        PackOutcome::AlreadyOn => format!("{} is already on.", capital(&name)),
        PackOutcome::AlreadyOff => format!("{} is already off.", capital(&name)),
        PackOutcome::NotPresent => format!("{} isn't saved, so nothing changed.", capital(&name)),
        PackOutcome::Blocked { by } if by == id => format!("The seal blocks {} {name}.", doing(change)),
        PackOutcome::Blocked { by } => format!("The seal on {} blocks {} {name}.", pack_name(&by), doing(change)),
        PackOutcome::Unknown => UNKNOWN_PACK.to_string(),
    };
    (reply, changed)
}

/// The topic text of a custom website rule, or None for any other rule.
pub fn custom_text(rule: &TechnologyManagementRule) -> Option<&str> {
    match &rule.target {
        Target::CustomWebsiteRule { text, .. } => Some(text.as_str()),
        _ => None,
    }
}

/// A short spoken form of a custom rule's topic: its first few words.
pub fn short_topic(text: &str, limit: usize) -> String {
    text.split_whitespace().take(limit).collect::<Vec<_>>().join(" ")
}

/// The custom rules an object names: the same words, or one inside the other on whole words.
/// An exact match wins over partial ones.
fn matching_custom(rules: &[TechnologyManagementRule], object: &[String]) -> Vec<usize> {
    if object.is_empty() {
        return Vec::new();
    }
    let spoken = object.join(" ");
    let mut exact = Vec::new();
    let mut partial = Vec::new();
    for (index, rule) in rules.iter().enumerate() {
        let Some(text) = custom_text(rule) else { continue };
        let text_words = words(text);
        if text_words.as_slice() == object {
            exact.push(index);
        } else if has_any(&text_words, &[spoken.as_str()]) || has_any(object, &[text]) {
            partial.push(index);
        }
    }
    if exact.is_empty() { partial } else { exact }
}

/// Turns a named custom rule on or off or removes it through `allow_edit`. None when nothing
/// matches and the sentence never said "custom", so the plain rule commands can answer.
pub fn rule(store: &mut NativeStore, verb: Verb, object: &[String], explicit: bool, now: &Moment, rules_path: &Path) -> Option<(String, bool)> {
    let found = matching_custom(&store.rules, object);
    match found.as_slice() {
        [] if explicit => Some((UNKNOWN_RULE.to_string(), false)),
        [] => None,
        [index] => Some(apply(store, *index, verb, now, rules_path)),
        [first, second, ..] => {
            let topic = |index: usize| short_topic(custom_text(&store.rules[index]).unwrap_or(""), 3);
            Some((
                format!(
                    "{} custom rules match, so nothing changed. Which one: {} or {}?",
                    found.len(),
                    topic(*first),
                    topic(*second)
                ),
                false,
            ))
        }
    }
}

fn apply(store: &mut NativeStore, index: usize, verb: Verb, now: &Moment, rules_path: &Path) -> (String, bool) {
    let rule = &store.rules[index];
    let name = format!("the {} rule", short_topic(custom_text(rule).unwrap_or(""), NAME_WORDS));
    let (field, value, direction, verb_text) = match verb {
        Verb::On | Verb::Block if rule.enabled => return (format!("{} is already on.", capital(&name)), false),
        Verb::Off | Verb::Allow if !rule.enabled => return (format!("{} is already off.", capital(&name)), false),
        Verb::On | Verb::Block => {
            let rule = &mut store.rules[index];
            rule.enabled = true;
            rule.updated_at = now.utc.to_rfc3339();
            return (format!("{} is now on.", capital(&name)), true);
        }
        Verb::Remove => ("rule", "delete", ChangeDirection::Delete, "removing"),
        Verb::Off | Verb::Allow => ("enabled", "false", ChangeDirection::Pause, "turning off"),
    };
    let proposal = ProposedEdit { field: field.to_string(), direction };
    let proof = passive(rule, rules_path, &proof_now(now));
    match allow_edit(rule, &proposal, now, &proof) {
        EditDecision::Blocked => (format!("The seal blocks {verb_text} {name}."), false),
        EditDecision::Queued => match &mut store.rules[index].seal {
            Seal::QueuedDelaySeal { pending_edits, .. } => {
                pending_edits.push(QueuedEdit {
                    key: field.to_string(),
                    value: value.to_string(),
                    requested_at: now.utc.to_rfc3339(),
                    cancelled: false,
                });
                (format!("Queued {verb_text} {name}. It waits for the seal's delay."), true)
            }
            _ => (format!("The seal blocks {verb_text} {name}."), false),
        },
        EditDecision::Allowed if verb == Verb::Remove => {
            store.rules.remove(index);
            (format!("Removed {name}."), true)
        }
        EditDecision::Allowed => {
            let rule = &mut store.rules[index];
            rule.enabled = false;
            rule.updated_at = now.utc.to_rfc3339();
            (format!("{} is now off.", capital(&name)), true)
        }
    }
}
