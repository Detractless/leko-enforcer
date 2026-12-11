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
use crate::dialog::spec;
use crate::seal_gate::rule_match::{has_any, words};
use crate::seal_gate::unlock_start::{passive, proof_now};

const NAME_WORDS: usize = 4;

/// The reply when a sentence names a pack outside the catalog.
pub fn unknown_pack() -> String {
    spec::say("packs.unknown", &[])
}

/// "the social media pack" for a pack id.
pub fn pack_name(id: &str) -> String {
    spec::say("packs.phrase_pack", &[("pack", policy_pack(id).map_or("unknown", |pack| pack.spoken))])
}

fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

/// The verb phrase of a pack change, as the spoken words.
fn doing(change: PackChange) -> String {
    spec::say(
        match change {
            PackChange::TurnOn => "rules.verbs.turning_on",
            PackChange::TurnOff => "rules.verbs.turning_off",
            PackChange::Remove => "rules.verbs.removing",
        },
        &[],
    )
}

/// Applies a spoken verb to one pack. Returns the reply and whether the rules list changed.
pub fn pack(store: &mut NativeStore, id: &'static str, verb: Verb, now: &Moment, rules_path: &Path) -> (String, bool) {
    let Some(kind) = policy_pack(id).map(|pack| pack.kind) else { return (unknown_pack(), false) };
    let name = pack_name(id);
    let cap = capital(&name);
    let change = match (kind, verb) {
        (PackKind::Allow, Verb::Block) => return (spec::say("packs.allow_only", &[("name", &cap)]), false),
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
        PackOutcome::TurnedOn => spec::say("rules.is_now_on", &[("name", &cap)]),
        PackOutcome::TurnedOff => spec::say("rules.is_now_off", &[("name", &cap)]),
        PackOutcome::Removed => spec::say("rules.removed", &[("name", &name)]),
        PackOutcome::Queued { .. } => spec::say("rules.queued", &[("verb", &doing(change)), ("name", &name)]),
        PackOutcome::AlreadyOn => spec::say("rules.is_already_on", &[("name", &cap)]),
        PackOutcome::AlreadyOff => spec::say("rules.is_already_off", &[("name", &cap)]),
        PackOutcome::NotPresent => spec::say("packs.not_saved", &[("name", &cap)]),
        PackOutcome::Blocked { by } if by == id => {
            spec::say("rules.seal_blocks", &[("verb", &doing(change)), ("name", &name)])
        }
        PackOutcome::Blocked { by } => {
            spec::say("packs.seal_on_other", &[("other", &pack_name(&by)), ("verb", &doing(change)), ("name", &name)])
        }
        PackOutcome::Unknown => unknown_pack(),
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
        [] if explicit => Some((spec::say("custom.unknown_rule", &[]), false)),
        [] => None,
        [index] => Some(apply(store, *index, verb, now, rules_path)),
        [first, second, ..] => {
            let topic = |index: usize| short_topic(custom_text(&store.rules[index]).unwrap_or(""), 3);
            let count = found.len().to_string();
            let reply = spec::say(
                "custom.many_match",
                &[("count", &count), ("first", &topic(*first)), ("second", &topic(*second))],
            );
            Some((reply, false))
        }
    }
}

fn apply(store: &mut NativeStore, index: usize, verb: Verb, now: &Moment, rules_path: &Path) -> (String, bool) {
    let rule = &store.rules[index];
    let name = spec::say("custom.phrase_rule", &[("topic", &short_topic(custom_text(rule).unwrap_or(""), NAME_WORDS))]);
    let cap = capital(&name);
    let (field, value, direction, verb_key) = match verb {
        Verb::On | Verb::Block if rule.enabled => return (spec::say("rules.is_already_on", &[("name", &cap)]), false),
        Verb::Off | Verb::Allow if !rule.enabled => return (spec::say("rules.is_already_off", &[("name", &cap)]), false),
        Verb::On | Verb::Block => {
            let rule = &mut store.rules[index];
            rule.enabled = true;
            rule.updated_at = now.utc.to_rfc3339();
            return (spec::say("rules.is_now_on", &[("name", &cap)]), true);
        }
        Verb::Remove => ("rule", "delete", ChangeDirection::Delete, "rules.verbs.removing"),
        Verb::Off | Verb::Allow => ("enabled", "false", ChangeDirection::Pause, "rules.verbs.turning_off"),
    };
    let verb_text = spec::say(verb_key, &[]);
    let proposal = ProposedEdit { field: field.to_string(), direction };
    let proof = passive(rule, rules_path, &proof_now(now));
    match allow_edit(rule, &proposal, now, &proof) {
        EditDecision::Blocked => (spec::say("rules.seal_blocks", &[("verb", &verb_text), ("name", &name)]), false),
        EditDecision::Queued => match &mut store.rules[index].seal {
            Seal::QueuedDelaySeal { pending_edits, .. } => {
                pending_edits.push(QueuedEdit {
                    key: field.to_string(),
                    value: value.to_string(),
                    requested_at: now.utc.to_rfc3339(),
                    cancelled: false,
                });
                (spec::say("rules.queued", &[("verb", &verb_text), ("name", &name)]), true)
            }
            _ => (spec::say("rules.seal_blocks", &[("verb", &verb_text), ("name", &name)]), false),
        },
        EditDecision::Allowed if verb == Verb::Remove => {
            store.rules.remove(index);
            (spec::say("rules.removed", &[("name", &name)]), true)
        }
        EditDecision::Allowed => {
            let rule = &mut store.rules[index];
            rule.enabled = false;
            rule.updated_at = now.utc.to_rfc3339();
            (spec::say("rules.is_now_off", &[("name", &cap)]), true)
        }
    }
}
