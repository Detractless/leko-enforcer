//! The policy hashes of the parts voice owns (terms, ladder, dialogue structure), joined to the
//! seven core owns, and the rule that a learned entry whose stored hashes differ from the policy
//! file reads as stale.

use std::collections::{BTreeMap, BTreeSet};

use leko_core::spec_lock;

use super::entry::{Book, Item, Status};
use crate::dialog::spec::{placeholders, Spec};
use crate::dialog::term_help::terms::TERM_FILE;

const LADDER_FILE: &str = include_str!("../../../docs/vocab/leko-ladder.json");

fn slots(texts: impl IntoIterator<Item = impl AsRef<str>>) -> String {
    let all: BTreeSet<String> = texts.into_iter().flat_map(|text| placeholders(text.as_ref())).collect();
    all.into_iter().collect::<Vec<_>>().join(",")
}

/// The structure of the dialogue: every key with its placeholders, every question with its
/// options, modes and links. The words themselves are not in it, so rewording a line or adding
/// a phrasing to a list leaves it alone.
pub fn dialogue_text(spec: &Spec) -> String {
    let mut out = Vec::new();
    for (key, text) in &spec.texts {
        let lines = spec.lists.get(key).map(|l| l.as_slice()).unwrap_or(&[]);
        out.push(format!("text {key} [{}]", slots(lines.iter().chain(std::iter::once(text)))));
    }
    for (id, node) in &spec.nodes {
        match &node.route {
            Some((yes, no)) => out.push(format!("node {id} route {yes} {no}")),
            None => out.push(format!("node {id} [{}]", slots([&node.say]))),
        }
        for option in &node.options {
            let next = option.next.as_deref().unwrap_or("-");
            out.push(format!("option {id}/{} {} {next}", option.id, option.mode));
        }
    }
    out.join("\n")
}

/// All ten hashes as the code gives them now.
pub fn all_hashes() -> BTreeMap<String, String> {
    let mut out = spec_lock::core_hashes();
    out.insert("terms".to_string(), spec_lock::hash_text(TERM_FILE));
    out.insert("ladder".to_string(), spec_lock::hash_text(LADDER_FILE));
    out.insert("dialogue".to_string(), spec_lock::hash_text(&dialogue_text(&crate::dialog::spec::default_spec())));
    out
}

/// The parts whose hash in the policy file differs from the code, each with its new hash.
pub fn mismatches() -> Vec<(String, String)> {
    spec_lock::mismatches(spec_lock::compiled(), &all_hashes())
}

/// Marks a live entry stale when any hash it stored differs from `policy`. An entry that
/// stored no hash touches no part and stays live. Returns true when any entry changed.
pub fn mark_stale(book: &mut Book, policy: &BTreeMap<String, String>) -> bool {
    let mut changed = false;
    for item in &mut book.items {
        if let Item::Entry(entry) = item {
            let differs = entry.hashes.iter().any(|(part, stored)| policy.get(part) != Some(stored));
            if entry.status == Status::Live && differs {
                entry.status = Status::Stale;
                changed = true;
            }
        }
    }
    changed
}
