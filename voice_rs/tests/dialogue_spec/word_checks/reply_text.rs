//! Reply checks: sentence length, dashes, placeholders the code fills, and the reworded copy of
//! the default words.

use std::collections::{BTreeMap, BTreeSet};

use leko_voice::dialog::spec::{self, placeholders, DEFAULT_SOURCE};

use super::crate_root;
use crate::guardrail::rust_files;

#[test]
fn the_capability_answer_uses_only_canonical_words_and_no_rule_example() {
    let _lock = crate::scripted_thread::serial();
    let said = crate::scripted_thread::Thread::with(vec![crate::scripted_thread::site_rule("v", "Block the Vivaldi app", &["vivaldi.com"], true)]).say("what can you do");
    assert_eq!(said, spec::say("general.capability", &[]), "the same words for every setup");
    for bad in ["policy pack", "seal a block", "Vivaldi", "vivaldi.com", "Your ", "such as", "Block the"] { assert!(!said.contains(bad), "{bad} in {said}"); }
    println!("the capability answer uses only canonical words and no rule example: ok");
}

/// How many sentences `text` has: a full stop, question mark or exclamation mark that ends a word.
pub fn sentence_count(text: &str) -> usize {
    let chars: Vec<char> = text.chars().collect();
    chars
        .iter()
        .enumerate()
        .filter(|(i, c)| matches!(c, '.' | '?' | '!') && chars.get(i + 1).is_none_or(|next| next.is_whitespace()))
        .count()
}

/// The slot names each key is filled with in `src` and in core's shared rule changes, for the call
/// sites that list their slots.
fn call_sites() -> BTreeMap<String, BTreeSet<String>> {
    let mut files = Vec::new();
    rust_files(&crate_root().join("src"), &mut files);
    rust_files(&crate_root().join("../core/src/seal_gate"), &mut files);
    let sources: Vec<String> = files.iter().map(|f| std::fs::read_to_string(f).unwrap()).collect();
    let words = spec::default_spec();
    let names: Vec<&String> = words.texts.keys().chain(words.nodes.keys()).collect();
    let mut found: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for name in names {
        let quoted = format!("\"{name}\"");
        for source in &sources {
            for (at, _) in source.match_indices(&quoted) {
                let rest = source[at + quoted.len()..].trim_start_matches([',', ' ', '\n']);
                let Some(list) = rest.strip_prefix("&[") else { continue };
                let end = list.find("])").unwrap_or(list.len());
                let slots = list[..end].split("(\"").skip(1).filter_map(|part| part.split('"').next()).map(str::to_string);
                found.entry(name.clone()).or_default().extend(slots);
            }
        }
    }
    found
}

/// Every default reply that is too long, has a dash, or holds a placeholder the code never fills.
pub fn reply_problems() -> Vec<String> {
    let words = spec::default_spec();
    let sites = call_sites();
    let header = DEFAULT_SOURCE.split("\n[").next().unwrap_or_default();
    let mut everything: BTreeSet<String> = sites.values().flatten().cloned().collect();
    everything.extend(placeholders(header));
    let mut problems = Vec::new();
    let mut check = |name: &str, text: &str, extra: &[&str]| {
        if sentence_count(text) > 2 {
            problems.push(format!("{name}: more than 2 sentences: {text}"));
        }
        if text.contains('\u{2014}') || text.contains('\u{2013}') {
            problems.push(format!("{name}: a dash in: {text}"));
        }
        let section = name.rsplit_once('.').map_or("", |(section, _)| section);
        let known = sites.get(name).unwrap_or(&everything);
        let unused = !sites.contains_key(name);
        for slot in placeholders(text) {
            let lower = format!("{}{}", slot[..1].to_lowercase(), &slot[1..]);
            let sibling = words.texts.contains_key(&format!("{section}.{lower}"));
            let documented = unused && everything.contains(&lower);
            if !known.contains(&slot) && !known.contains(&lower) && !sibling && !documented && !extra.contains(&lower.as_str()) {
                problems.push(format!("{name}: no code fills {{{slot}}}"));
            }
        }
    };
    for (key, text) in &words.texts {
        check(key, text, &[]);
    }
    for (id, node) in &words.nodes {
        check(id, &node.say, &[]);
        for option in &node.options {
            check(&format!("{id}.{}", option.id), &option.label, &["domain", "app", "pack"]);
        }
    }
    problems
}

/// The default text with every sentence reworded and every placeholder kept, so a test can run the
/// same talk on different words.
pub fn reworded_source() -> String {
    const KEPT: [&str; 13] = [
        "id", "label", "mode", "next", "hears", "source", "value", "option_set", "yes_next", "no_next", "kind", "to_until", "to_countdown",
    ];
    let mut out = String::new();
    // Inside a multi line list of lines (`greeting = [` ... `]`) every quoted line is reworded.
    let mut in_list = false;
    for line in DEFAULT_SOURCE.lines() {
        let bare_key = line.split_once(" = [").filter(|(_, rest)| rest.trim().is_empty()).map(|(key, _)| key.trim());
        if bare_key.is_some_and(|key| !KEPT.contains(&key) && !key.starts_with('#')) {
            in_list = true;
        } else if in_list && line.trim() == "]" {
            in_list = false;
        } else if in_list && line.trim_start().starts_with('"') {
            let inner = line.trim().trim_end_matches(',');
            let slots: String = placeholders(inner).iter().map(|p| format!(" {{{p}}}")).collect();
            out.push_str(&format!("  \"Reworded here{slots}\",\n"));
            continue;
        }
        let reworded = line.split_once(" = \"").filter(|(key, value)| {
            let bare = key.trim();
            !line.trim_start().starts_with('#') && !KEPT.contains(&bare) && value.ends_with('"') && !value.ends_with("\\\"")
        });
        match reworded {
            Some((key, value)) => {
                let inner = &value[..value.len() - 1];
                let slots: String = placeholders(inner).iter().map(|p| format!(" {{{p}}}")).collect();
                out.push_str(&format!("{key} = \"Reworded here{slots}\"\n"));
            }
            None => {
                out.push_str(line);
                out.push('\n');
            }
        }
    }
    out
}
