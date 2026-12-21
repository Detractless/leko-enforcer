//! The plain answers a waiting question or block draft takes without the model: yes, no and a
//! sentence that is only a length. The turn steps in `actions` act on them.

use super::spoken_length::{small_number, unit_minutes};

pub const YES: &[&str] = &["yes", "yes please", "yep", "yeah", "confirm", "go ahead", "do it", "sounds good", "yes confirm"];
pub const NO: &[&str] = &[
    "no", "nope", "no thanks", "cancel", "cancel that", "never mind", "forget it", "scratch that", "nevermind", "cancel it",
    "forget that", "forget about it",
];
/// Words that may come before a no ("none, never mind", "oh forget it") or after it ("cancel that please").
const NO_LEADS: &[&str] = &["no", "none", "nope", "nah", "oh", "ok", "okay", "actually", "um", "uh", "just", "please", "then", "so", "well"];
const NO_TAILS: &[&str] = &["please", "then", "thanks", "anyway"];
const LENGTH_FILLER: &[&str] = &["for", "about", "make", "it", "just", "only", "a", "an", "half", "and", "maybe", "um", "uh"];
/// Words that ask for a block without naming one.
pub const VAGUE: &[&str] = &["something", "a site", "a website", "some sites", "some websites", "some stuff"];

/// Lower case words joined by single spaces, with punctuation dropped.
pub fn plain(text: &str) -> String {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

pub fn is_yes(said: &str) -> bool {
    YES.contains(&said)
}

/// A no or a natural cancel, with only lead words ("no, never mind") and polite tails around it.
pub fn is_no(said: &str) -> bool {
    let mut words: Vec<&str> = said.split(' ').collect();
    while words.len() > 1 && words.last().is_some_and(|w| NO_TAILS.contains(w)) {
        words.pop();
    }
    (0..words.len()).any(|at| words[..at].iter().all(|w| NO_LEADS.contains(w)) && NO.contains(&words[at..].join(" ").as_str()))
}

/// True when every word is part of a spoken length, such as "for two hours" or "90 minutes".
pub fn only_a_length(said: &str) -> bool {
    let number = |w: &str| w.chars().all(|c| c.is_ascii_digit()) || small_number(w).is_some();
    let all_length = said.split(' ').all(|w| LENGTH_FILLER.contains(&w) || unit_minutes(w).is_some() || number(w));
    // Filler alone, such as "um", is not a length.
    all_length && said.split(' ').any(|w| unit_minutes(w).is_some() || number(w))
}


/// Standalone abandonment, including an optional negative answer before the cancel.
pub fn explicit_cancel(text: &str) -> bool {
    let said = plain(text);
    let said = said.trim_start_matches("no ").trim_start_matches("none ");
    matches!(said, "cancel" | "cancel that" | "never mind" | "forget it" | "forget that" | "scratch that")
}
