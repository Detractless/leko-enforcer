//! Reads the extra words of a one-turn command: "call it NAME", a leading "Minimize" and routine
//! hours such as "weekdays 9 to 5". What is left is the sentence the target and length readers see.

use leko_core::models::Penalty;

use crate::dialog::rule_draft::NameChoice;

/// What the shortcut words add to a command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Extras {
    /// "call it Work Focus" gives Typed; "call it" with no name gives Default.
    pub name: Option<NameChoice>,
    /// "Minimize Discord" gives Force Minimize; no penalty word gives None.
    pub penalty: Option<Penalty>,
    /// The sentence without the name tail and with "minimize" read as "block".
    pub rest: String,
}

const NAME_CUES: &[&str] = &["call it", "name it", "call the rule", "name the rule", "and call it", "named", "called"];
const MINIMIZE: &[&str] = &["force minimize", "force minimise", "minimize", "minimise", "hide"];

/// The part of `text` before the first name cue and the name after it, when there is a cue.
fn split_name(text: &str) -> (String, Option<NameChoice>) {
    let lower = text.to_ascii_lowercase();
    let found = NAME_CUES.iter().filter_map(|cue| lower.find(&format!(" {cue}")).map(|at| (at, cue.len() + 1))).min();
    let Some((at, len)) = found else {
        return (text.to_string(), None);
    };
    let before = text[..at].trim().trim_end_matches(',').trim().to_string();
    let named = text[at + len..].trim();
    let typed = crate::dialog::spec::dialogue_flow::guided_finish::clean_typed_name(named);
    let name = if typed.is_empty() { NameChoice::Default } else { NameChoice::Typed(typed) };
    (before, Some(name))
}

/// Splits the shortcut words off a one-turn command.
pub fn read(text: &str) -> Extras {
    let (before, name) = split_name(text);
    let lower = before.to_ascii_lowercase();
    let lead = MINIMIZE.iter().find(|word| lower.starts_with(&format!("{word} ")));
    match lead {
        Some(word) => Extras {
            name,
            penalty: Some(Penalty::ForceMinimize),
            rest: format!("block {}", before[word.len()..].trim()),
        },
        None => Extras { name, penalty: None, rest: before },
    }
}
