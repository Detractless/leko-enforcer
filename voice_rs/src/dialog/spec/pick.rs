//! Matching what the user said or typed to one option of a node: by its label or its `hears`
//! words, as whole words, longest match winning.

use super::model::{Node, OptionDef};

pub(super) fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !(c.is_alphanumeric() || c == '\''))
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

pub(super) fn contains_run(heard: &[String], phrase: &[String]) -> bool {
    !phrase.is_empty() && heard.windows(phrase.len()).any(|window| window == phrase)
}

/// True when `heard` is the label or a `hears` phrase of an option and nothing more.
pub fn only_an_option(node: &Node, heard: &str) -> bool {
    let said = words(heard);
    let phrases = node.options.iter().flat_map(|option| option.hears.iter().chain([&option.label]));
    !said.is_empty() && phrases.into_iter().any(|phrase| words(phrase) == said)
}

/// The option of `node` the `heard` words name, or None. Labels with a `{slot}` or a trailing
/// ellipsis are not matched by label, only by `hears`.
pub fn pick_option<'a>(node: &'a Node, heard: &str) -> Option<&'a OptionDef> {
    let said = words(heard);
    let mut best: Option<(usize, &OptionDef)> = None;
    for option in &node.options {
        let label = (!option.label.contains('{') && !option.label.ends_with('…')).then(|| option.label.as_str());
        for phrase in option.hears.iter().map(String::as_str).chain(label) {
            let phrase = words(phrase);
            if contains_run(&said, &phrase) && best.is_none_or(|(len, _)| phrase.len() > len) {
                best = Some((phrase.len(), option));
            }
        }
    }
    best.map(|(_, option)| option)
}
