//! Placeholders in the dialogue file: finding them in a sentence and filling them from the slots
//! the calling code gives. A name written with a capital first letter ({Target}) is the slot of
//! the same name with a capital first letter on its value. A placeholder nothing fills is
//! dropped with its braces, so a raw {name} is never spoken.

use std::collections::BTreeSet;

/// (start, end, name) of every {name} in `text`; the name is letters and underscores only.
fn spans(text: &str) -> Vec<(usize, usize, String)> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(open) = text[from..].find('{').map(|at| at + from) {
        let Some(close) = text[open..].find('}').map(|at| at + open) else { break };
        let name = &text[open + 1..close];
        if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphabetic() || c == '_') {
            found.push((open, close + 1, name.to_string()));
            from = close + 1;
        } else {
            from = open + 1;
        }
    }
    found
}

fn lower_first(name: &str) -> String {
    let mut chars = name.chars();
    chars.next().map_or_else(String::new, |c| c.to_lowercase().chain(chars).collect())
}

fn upper_first(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

/// The slot names a sentence uses, with {Target} counted as target.
pub fn placeholders(text: &str) -> BTreeSet<String> {
    spans(text).into_iter().map(|(_, _, name)| lower_first(&name)).collect()
}

/// `text` with every placeholder filled from `slots`, else from `sibling` (another key of the
/// same section), else dropped.
pub fn fill(text: &str, slots: &[(&str, &str)], sibling: &dyn Fn(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(text.len() + 24);
    let mut at = 0;
    let mut dropped = false;
    for (start, end, raw) in spans(text) {
        out.push_str(&text[at..start]);
        let name = lower_first(&raw);
        let value = slots.iter().find(|(slot, _)| *slot == name).map(|(_, v)| (*v).to_string()).or_else(|| sibling(&name));
        match value {
            Some(value) if raw != name => out.push_str(&upper_first(&value)),
            Some(value) => out.push_str(&value),
            None => dropped = true,
        }
        at = end;
    }
    out.push_str(&text[at..]);
    if dropped {
        out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    }
    out
}
