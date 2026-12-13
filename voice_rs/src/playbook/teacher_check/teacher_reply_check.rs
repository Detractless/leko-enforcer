//! The gate for a learned reply line. A line is accepted only when it is short, plain words,
//! holds only the five live values, claims no change and describes no outside app or site.
//! Names, numbers and words must come from the user's own sentence, from what Maeve already says
//! in the dialogue file, from the closed list or from the policy file's `extra_words`.

use std::collections::BTreeSet;
use std::sync::OnceLock;

use super::closed_words::{CLAIM_SUBJECTS, CLAIM_VERBS, CLOSED_WORDS, DESCRIBING, LIVE_VALUES, OUTSIDE_NOUNS};
use crate::dialog::spec::{self, placeholders};

/// Why a line was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reject {
    TooLong,
    Url,
    Markdown,
    UnknownValue(String),
    ChangeClaim(String),
    OutsideApp,
    UnknownWord(String),
}

const TOP_LEVEL_DOMAINS: [&str; 8] = [".com", ".org", ".net", ".io", ".app", ".dev", ".co", ".ai"];

/// The words Maeve already says, from the compiled-in dialogue file.
fn spec_words() -> &'static BTreeSet<String> {
    static WORDS: OnceLock<BTreeSet<String>> = OnceLock::new();
    WORDS.get_or_init(|| {
        let words = spec::default_spec();
        let mut out = BTreeSet::new();
        let lines = words.texts.values().chain(words.lists.values().flatten()).chain(words.nodes.values().map(|n| &n.say));
        for line in lines {
            out.extend(tokens(&strip_values(line)));
        }
        out
    })
}

/// `text` without its `{value}` spans.
fn strip_values(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        match rest[open..].find('}') {
            Some(close) => rest = &rest[open + close + 1..],
            None => {
                out.push_str(&rest[open..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// Lowercase words, apostrophes kept, digits kept as numbers ("3:42" is "3" and "42").
pub fn tokens(text: &str) -> Vec<String> {
    let lower = text.to_lowercase().replace('\u{2019}', "'");
    lower
        .split(|c: char| !(c.is_alphanumeric() || c == '\''))
        .map(|word| word.trim_matches('\'').to_string())
        .filter(|word| !word.is_empty())
        .collect()
}

fn sentences(line: &str) -> usize {
    let mut count = 0;
    let mut chars = line.trim().chars().peekable();
    let mut open = false;
    while let Some(c) = chars.next() {
        let stop = matches!(c, '.' | '!' | '?');
        if !c.is_whitespace() && !stop {
            open = true;
        }
        if stop && open && chars.peek().is_none_or(|next| next.is_whitespace()) {
            count += 1;
            open = false;
        }
    }
    count + usize::from(open)
}

fn has_url(plain: &str) -> bool {
    let lower = plain.to_lowercase();
    lower.contains("http") || lower.contains("www.") || lower.contains("://") || lower.split_whitespace().any(|part| {
        let part = part.trim_end_matches(|c: char| matches!(c, '.' | ',' | '!' | '?'));
        TOP_LEVEL_DOMAINS.iter().any(|tld| part.ends_with(tld) && part.len() > tld.len())
    })
}

fn has_markdown(plain: &str) -> bool {
    let line = plain.trim_start();
    plain.contains(['*', '_', '`', '#', '<', '>', '|']) || plain.contains("](") || line.starts_with("- ") || line.starts_with("1.")
}

fn claims_change(words: &[String]) -> Option<String> {
    for (at, word) in words.iter().enumerate() {
        let before = &words[at.saturating_sub(3)..at];
        if CLAIM_VERBS.contains(&word.as_str()) && before.iter().any(|w| CLAIM_SUBJECTS.contains(&w.as_str())) {
            return Some(word.clone());
        }
    }
    None
}

fn describes_outside_app(plain: &str, words: &[String]) -> bool {
    let lower = plain.to_lowercase();
    let named = ["is a ", "is an ", "are a ", "is the ", "it's a ", "it's an "].iter().any(|start| lower.contains(start));
    let noun = words.iter().any(|w| OUTSIDE_NOUNS.contains(&w.as_str()));
    let describing = words.iter().any(|w| DESCRIBING.contains(&w.as_str()));
    (named || describing) && noun
}

/// Checks one template line. `said` are the sentences the user says to get it, and `extra` are
/// the policy file's extra words.
pub fn check_line(line: &str, said: &[String], extra: &[String]) -> Result<(), Reject> {
    if sentences(line) > 2 {
        return Err(Reject::TooLong);
    }
    let plain = strip_values(line);
    if has_url(&plain) {
        return Err(Reject::Url);
    }
    if plain.contains(['{', '}']) {
        return Err(Reject::UnknownValue(plain));
    }
    if has_markdown(&plain) {
        return Err(Reject::Markdown);
    }
    if let Some(bad) = placeholders(line).into_iter().find(|name| !LIVE_VALUES.contains(&name.as_str())) {
        return Err(Reject::UnknownValue(bad));
    }
    let words = tokens(&plain);
    if let Some(verb) = claims_change(&words) {
        return Err(Reject::ChangeClaim(verb));
    }
    if describes_outside_app(&plain, &words) {
        return Err(Reject::OutsideApp);
    }
    let from_user: BTreeSet<String> = said.iter().flat_map(|text| tokens(text)).collect();
    let extra: BTreeSet<String> = extra.iter().flat_map(|word| tokens(word)).collect();
    let allowed = |word: &String| {
        let number = word.chars().all(|c| c.is_ascii_digit());
        (!number && CLOSED_WORDS.contains(&word.as_str())) || from_user.contains(word) || spec_words().contains(word) || extra.contains(word)
    };
    match words.iter().find(|word| !allowed(word)) {
        Some(word) => Err(Reject::UnknownWord(word.clone())),
        None => Ok(()),
    }
}
