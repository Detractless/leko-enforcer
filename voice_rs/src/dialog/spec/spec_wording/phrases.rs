//! The sentences of a greeting, an "are you there" check and a thanks, with their pre-written
//! lines. Instant answers them at once. With another model picked, that model answers them; the
//! pre-written line is used only when that model fails, is too slow or is gone, or while the app
//! waits for an answer. The lists live in `voice_rs/dialogue/spoken_phrases.toml`, compiled in.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use crate::dialog::spec;

/// The tracked phrase lists, compiled into the program.
pub const PHRASE_SOURCE: &str = include_str!("../../../../dialogue/spoken_phrases.toml");

/// The phrase lists by name: `greeting`, `presence`, `ack`, and `boundary.<kind>` for the keywords.
pub fn lists() -> &'static BTreeMap<String, Vec<String>> {
    static LISTS: OnceLock<BTreeMap<String, Vec<String>>> = OnceLock::new();
    LISTS.get_or_init(|| parse(PHRASE_SOURCE))
}

/// Lists out of phrase-file text. A broken file gives no lists and one logged line, so every
/// sentence then goes to the router.
pub fn parse(source: &str) -> BTreeMap<String, Vec<String>> {
    let table: toml::Table = match source.parse() {
        Ok(table) => table,
        Err(error) => {
            eprintln!("[leko-voice] the phrase file is broken, so no phrase is answered at once: {error}");
            return BTreeMap::new();
        }
    };
    let mut out = BTreeMap::new();
    for (name, value) in &table {
        match value {
            toml::Value::Array(items) => {
                out.insert(name.clone(), strings(items));
            }
            toml::Value::Table(inner) => {
                for (kind, items) in inner {
                    if let Some(items) = items.as_array() {
                        out.insert(format!("{name}.{kind}"), strings(items));
                    }
                }
            }
            _ => {}
        }
    }
    out
}

fn strings(items: &[toml::Value]) -> Vec<String> {
    items.iter().filter_map(|item| item.as_str()).map(str::to_string).collect()
}

/// Lower case words with the marks and the name "maeve" taken out, joined by single spaces.
pub fn plain_words(text: &str) -> String {
    let lower = text.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !(c.is_alphanumeric() || c == '\''))
        .filter(|word| !word.is_empty() && *word != "maeve")
        .collect();
    words.join(" ")
}

/// A canned reply: what the turn reports it predicted, and what Maeve says.
pub fn canned(text: &str) -> Option<(&'static str, String)> {
    canned_from(lists(), text)
}

/// Words a presence check may start or end with ("hey, um, is anyone there right now").
const PRESENCE_LEADS: &[&str] = &["hello", "hey", "hi", "oh", "um", "uh", "so", "okay", "ok"];
const PRESENCE_TAILS: &[&str] = &["currently", "now", "right", "still", "please", "at", "all", "today", "yet", "anymore"];

/// The words with presence leads and tails taken off; at least two words are always kept.
fn presence_core(words: &str) -> String {
    let mut list: Vec<&str> = words.split(' ').collect();
    while list.len() > 2 && PRESENCE_LEADS.contains(&list[0]) {
        list.remove(0);
    }
    while list.len() > 2 && list.last().is_some_and(|w| PRESENCE_TAILS.contains(w)) {
        list.pop();
    }
    list.join(" ")
}

/// `canned` against given lists, so a test can use its own.
pub fn canned_from(lists: &BTreeMap<String, Vec<String>>, text: &str) -> Option<(&'static str, String)> {
    let words = plain_words(text);
    let is = |name: &str| lists.get(name).is_some_and(|phrases| phrases.iter().any(|p| plain_words(p) == words));
    let core = presence_core(&words);
    let presence = lists.get("presence").is_some_and(|phrases| phrases.iter().any(|p| plain_words(p) == core));
    if is("presence") || presence {
        Some(("presence", spec::say("general.presence", &[])))
    } else if is("greeting") {
        Some(("greeting", spec::say("general.greeting", &[])))
    } else if is("ack") {
        Some(("acknowledgment", spec::say("general.ack", &[])))
    } else {
        None
    }
}
