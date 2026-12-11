//! The plain answers a waiting question or block draft takes without the model: yes, no and a
//! sentence that is only a length. The turn steps in `actions` act on them.

use super::spoken_length::{small_number, unit_minutes};

pub const YES: &[&str] = &["yes", "yes please", "yep", "yeah", "confirm", "go ahead", "do it", "sounds good", "yes confirm"];
pub const NO: &[&str] = &["no", "nope", "no thanks", "cancel", "cancel that", "never mind", "forget it", "scratch that"];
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

pub fn is_no(said: &str) -> bool {
    NO.contains(&said)
}

/// True when every word is part of a spoken length, such as "for two hours" or "90 minutes".
pub fn only_a_length(said: &str) -> bool {
    let number = |w: &str| w.chars().all(|c| c.is_ascii_digit()) || small_number(w).is_some();
    let all_length = said.split(' ').all(|w| LENGTH_FILLER.contains(&w) || unit_minutes(w).is_some() || number(w));
    // Filler alone, such as "um", is not a length.
    all_length && said.split(' ').any(|w| unit_minutes(w).is_some() || number(w))
}
