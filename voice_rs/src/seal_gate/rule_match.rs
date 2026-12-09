//! Whole-word keyword matching, and finding the rules a spoken sentence names.

use leko_core::TechnologyManagementRule;
use serde_json::Value;

/// The words of a sentence, lowercased. Dots and dashes stay inside a word so a site such as
/// `reddit.com` is one word; a dot, dash or quote at either end is dropped.
pub fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !(c.is_alphanumeric() || c == '.' || c == '-' || c == '\''))
        .map(|word| word.trim_matches(|c: char| c == '.' || c == '-' || c == '\''))
        .filter(|word| !word.is_empty())
        .map(str::to_string)
        .collect()
}

/// True when a keyword appears as whole words, in order, so "credit" never counts as "edit".
pub fn has_any(said: &[String], keywords: &[&str]) -> bool {
    keywords.iter().any(|keyword| {
        let parts = words(keyword);
        !parts.is_empty() && said.windows(parts.len()).any(|window| window == parts.as_slice())
    })
}

/// The positions of the rules a sentence names: by the spoken site (one of the rule's sites or
/// apps, a subdomain counts, or a word of its name), or by the rule's whole name said in order.
/// A sentence that names no rule gets none, never a fallback to the first rule.
pub fn named_rules(rules: &[TechnologyManagementRule], said: &[String], site: Option<&str>) -> Vec<usize> {
    rules
        .iter()
        .enumerate()
        .filter(|(_, rule)| site.is_some_and(|site| names_site(rule, site)) || has_any(said, &[rule.name.as_str()]))
        .map(|(index, _)| index)
        .collect()
}

fn names_site(rule: &TechnologyManagementRule, site: &str) -> bool {
    if words(&rule.name).iter().any(|word| word == site) {
        return true;
    }
    let target = serde_json::to_value(&rule.target).unwrap_or(Value::Null);
    let subdomain = format!(".{site}");
    strings_in(&target).iter().any(|value| {
        let value = value.to_lowercase();
        value == site || value.ends_with(&subdomain)
    })
}

fn strings_in(value: &Value) -> Vec<String> {
    match value {
        Value::String(text) => vec![text.clone()],
        Value::Array(items) => items.iter().flat_map(strings_in).collect(),
        Value::Object(map) => map
            .iter()
            .filter(|(key, _)| key.as_str() != "kind")
            .flat_map(|(_, inner)| strings_in(inner))
            .collect(),
        _ => Vec::new(),
    }
}
