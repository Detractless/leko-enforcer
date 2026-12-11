//! Answers "list my custom rules" and "what policy packs are on" from the rules file in one or
//! two short sentences: at most five names, then "and N more", and "Nothing is on" when empty.

use leko_core::models::{pack_id_of, POLICY_PACKS};
use leko_core::store::native_json::NativeStore;

use super::pack_change::{custom_text, short_topic};
use crate::dialog::spec;
use crate::seal_gate::rule_match::has_any;

/// Which list a sentence asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListKind {
    CustomRules,
    Packs,
}

const SHOWN: usize = 5;
const TOPIC_WORDS: usize = 3;
const ASKING: &[&str] = &["list", "what", "which", "show", "tell me", "read"];

/// The list a sentence names, if any. Packs win when both are named.
pub fn kind(said: &[String]) -> Option<ListKind> {
    if has_any(said, &["pack", "packs", "category", "categories"]) {
        Some(ListKind::Packs)
    } else if has_any(said, &["custom rule", "custom rules", "custom website rule", "custom website rules"]) {
        Some(ListKind::CustomRules)
    } else {
        None
    }
}

/// True when the sentence asks a question or for a list, so a change turn can answer it too.
pub fn is_asking(said: &[String]) -> bool {
    has_any(said, ASKING)
}

/// "a", "a and b", "a, b and c", or the first five then "and N more".
fn joined(names: &[String]) -> String {
    if names.len() > SHOWN {
        let more = (names.len() - SHOWN).to_string();
        return spec::say("custom.list_and_more", &[("names", &names[..SHOWN].join(", ")), ("more", &more)]);
    }
    match names {
        [] => String::new(),
        [only] => only.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// The spoken answer for one list. App and site rules are never custom rules.
pub fn reply(kind: ListKind, store: &NativeStore) -> String {
    let enabled = store.rules.iter().filter(|rule| rule.enabled);
    match kind {
        ListKind::CustomRules => {
            let names: Vec<String> =
                enabled.filter_map(|rule| custom_text(rule)).map(|text| short_topic(text, TOPIC_WORDS)).collect();
            if names.is_empty() {
                return spec::say("custom.list_none", &[]);
            }
            spec::say("custom.list_on", &[("rules", &joined(&names))])
        }
        ListKind::Packs => {
            let on: Vec<&str> = enabled.filter_map(|rule| pack_id_of(&rule.target)).collect();
            let names: Vec<String> =
                POLICY_PACKS.iter().filter(|pack| on.contains(&pack.id)).map(|pack| pack.spoken.to_string()).collect();
            if names.is_empty() {
                return spec::say("packs.list_none", &[]);
            }
            spec::say("packs.list_on", &[("packs", &joined(&names))])
        }
    }
}
