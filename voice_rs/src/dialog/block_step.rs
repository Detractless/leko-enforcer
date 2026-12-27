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

/// Words that open a yes and phrases that may follow it without changing what it agrees to.
const YES_LEADS: &[&str] = &["yes", "yep", "yeah", "yup"];
const YES_TAILS: &[&[&str]] = &[&["delete", "it"], &["delete", "that"], &["please"], &["do", "it"], &["go", "ahead"], &["confirm"], &["thanks"]];

/// A yes: one of the plain forms, or a yes lead with only safe tails ("yes, delete it").
/// Anything else after the lead ("yes but keep it", "yes delete the other one") is not a yes.
pub fn is_yes(said: &str) -> bool {
    if YES.contains(&said) {
        return true;
    }
    let words: Vec<&str> = said.split(' ').collect();
    if words.len() < 2 || !YES_LEADS.contains(&words[0]) {
        return false;
    }
    let mut rest = &words[1..];
    while !rest.is_empty() {
        let Some(tail) = YES_TAILS.iter().find(|t| rest.starts_with(t)) else { return false };
        rest = &rest[tail.len()..];
    }
    true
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

/// Words that may come before a question and ask nothing themselves ("now what is a pass").
const QUESTION_LEADS: &[&str] =
    &["now", "so", "okay", "ok", "and", "wait", "but", "hey", "um", "uh", "well", "oh", "hmm", "actually", "sorry", "maeve", "right", "alright", "also", "first"];
/// Words after "do", "will", "when" and the like that make the sentence a question.
const ASKED_OF: &[&str] = &["i", "you", "we", "they", "leko"];
const HELPING: &[&str] = &["do", "does", "did", "will", "would", "should", "can", "could", "is", "are"];
/// Phrases that ask wherever they stand. Each is whole plain words.
const ASKS_INSIDE: &[&str] =
    &["tell me", "difference between", "versus", "i don t understand", "i dont understand", "i do not understand", "what do you mean", "what does"];

/// True when the message asks something instead of answering what waits: a question word after
/// any lead-in words, "tell me", "explain", a comparison, or a question mark on four or more
/// words. "How about an hour" and "do it" are still answers. The caller lets a button's own words win.
pub fn asks(text: &str) -> bool {
    let said = plain(text);
    let mut words: Vec<&str> = said.split(' ').collect();
    while words.len() > 1 && QUESTION_LEADS.contains(&words[0]) {
        words.remove(0);
    }
    let (first, second) = (words[0], words.get(1).copied().unwrap_or(""));
    let opens = match first {
        "what" | "whats" | "which" | "why" | "who" | "whos" | "where" | "is" | "are" | "does" => !second.is_empty(),
        "how" => !matches!(second, "" | "about"),
        "when" => HELPING.contains(&second),
        "can" | "could" | "do" | "did" | "will" | "would" | "should" => ASKED_OF.contains(&second),
        "explain" => true,
        _ => false,
    };
    let padded = format!(" {} ", words.join(" "));
    opens || ASKS_INSIDE.iter().any(|phrase| padded.contains(&format!(" {phrase} "))) || (text.trim_end().ends_with('?') && words.len() >= 4)
}

/// Openers shaped like a question, and softer lead ins. Each is whole words.
const ASKING: &[&str] = &["can you", "could you", "would you", "will you", "can we", "could we", "can i", "could i"];
const SOFT: &[&str] = &[
    "i want you to", "i want to", "i need you to", "i need to", "i would like you to", "i would like to", "id like you to", "id like to",
    "go ahead and", "please", "just", "hey", "okay", "ok", "so", "now", "then", "and", "maeve", "kindly",
];

fn lead(bare: &[String], openers: &[&str]) -> Option<usize> {
    openers.iter().find_map(|opener| {
        let parts: Vec<&str> = opener.split(' ').collect();
        (bare.len() > parts.len() && bare.iter().zip(&parts).all(|(word, part)| word == part)).then_some(parts.len())
    })
}

/// The sentence without its polite opener ("Can you please turn it off?" gives "turn it off?"),
/// and whether a question shaped opener was dropped. The rest keeps its own spelling.
pub fn drop_opener(text: &str) -> (String, bool) {
    let words: Vec<&str> = text.split_whitespace().collect();
    let bare: Vec<String> = words.iter().map(|w| w.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()).collect();
    let (mut at, mut asked) = (0, false);
    while let Some((n, question)) = lead(&bare[at..], ASKING).map(|n| (n, true)).or_else(|| lead(&bare[at..], SOFT).map(|n| (n, false))) {
        at += n;
        asked |= question;
    }
    (words[at..].join(" "), asked)
}

/// What a command asks to do with saved rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleAct {
    Off,
    On,
    Delete,
    Seal,
}

const PAIR_VERBS: &[&str] = &["turn", "switch", "shut", "flip", "put"];
const OFF_VERBS: &[&str] = &["disable", "deactivate", "pause"];
const ON_VERBS: &[&str] = &["enable", "activate", "resume", "unpause", "reactivate"];
/// "Remove" is a delete only next to one of these, so "remove Reddit" stays an edit of a rule.
const REMOVE_NEEDS: &[&str] = &["rule", "rules", "one", "ones", "them", "all", "both", "everything"];

/// The action a command starts with, the words left to name rules, and the state the sentence
/// filters by ("the ones that are off"). `said` is plain words with the opener dropped. None
/// when it is not one clear action, such as a sentence with both "on" and "off".
pub fn rule_act(said: &str) -> Option<(RuleAct, Vec<String>, Option<bool>)> {
    let mut words: Vec<String> = said.split(' ').map(str::to_string).collect();
    let mut state = None;
    let is = |w: &String, list: &[&str]| list.contains(&w.as_str());
    if let Some(at) = words.iter().position(|w| is(w, &["that", "which", "thats"])) {
        let from = at + 1;
        let mut end = from;
        while words.get(end).is_some_and(|w| is(w, &["are", "is", "currently", "still"])) {
            end += 1;
        }
        if (words[at] == "thats" || end > from) && words.get(end).is_some_and(|w| is(w, &["on", "off"])) {
            state = Some(words[end] == "on");
            words.drain(at..=end);
        }
    } else if let Some(at) = words.windows(3).position(|w| w[0] == "the" && is(&w[1], &["on", "off"]) && is(&w[2], &["one", "ones"])) {
        state = Some(words.remove(at + 1) == "on");
    }
    let verb = words.first()?.clone();
    words.remove(0);
    let act = if PAIR_VERBS.contains(&verb.as_str()) {
        let found: Vec<usize> = (0..words.len()).filter(|at| is(&words[*at], &["on", "off"])).collect();
        let [at] = found[..] else { return None };
        if words.remove(at) == "on" { RuleAct::On } else { RuleAct::Off }
    } else if verb == "stop" && words.first().is_some_and(|w| w == "blocking") {
        words.remove(0);
        RuleAct::Off
    } else if OFF_VERBS.contains(&verb.as_str()) {
        RuleAct::Off
    } else if ON_VERBS.contains(&verb.as_str()) {
        RuleAct::On
    } else if matches!(verb.as_str(), "delete" | "erase" | "trash") || verb == "remove" && words.iter().any(|w| is(w, REMOVE_NEEDS)) {
        RuleAct::Delete
    } else if matches!(verb.as_str(), "seal" | "lock") {
        RuleAct::Seal
    } else {
        return None;
    };
    Some((act, words, state))
}

/// Standalone abandonment, including an optional negative answer before the cancel.
pub fn explicit_cancel(text: &str) -> bool {
    let said = plain(text);
    let said = said.trim_start_matches("no ").trim_start_matches("none ");
    matches!(said, "cancel" | "cancel that" | "never mind" | "forget it" | "forget that" | "scratch that")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yes_with_a_safe_tail_counts_and_yes_with_another_thing_does_not() {
        for yes in ["yes, delete it.", "yes delete that", "yes please", "yes, do it", "yeah go ahead", "yes please delete it", "yes", "go ahead", "yes confirm"] {
            assert!(is_yes(&plain(yes)), "{yes}");
        }
        for not in ["yes, delete the other one", "yes but keep it", "yes delete youtube", "delete it", "no", "yes delete it and the other one", "yesterday"] {
            assert!(!is_yes(&plain(not)), "{not}");
        }
    }
}
