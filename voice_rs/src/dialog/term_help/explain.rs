//! "What does seal mean?": the term's spoken definition from the term file and nothing else, so
//! the same words come back whatever rules exist. "What is FluidVoice?" for an installed app gets
//! its local status. A word that is neither gets a plain "not a Leko word" for the "mean" shapes,
//! and is passed on to the router and the Teacher for every other shape.

use super::terms::{self, Term};
use crate::app_catalog::name_match::{answer_query, find, Found};
use crate::dialog::actions::capitalized;
use crate::dialog::setup::{InstalledApp, LiveSetupSnapshot};
use crate::dialog::spec;

/// Question shapes where any word may follow; an unknown word gets the term list.
const OPEN_ASKS: &[(&str, &str)] = &[
    ("what does ", " mean"),
    ("what do ", " mean"),
    ("what is the meaning of ", ""),
    ("whats the meaning of ", ""),
    ("what s the meaning of ", ""),
    ("define ", ""),
    ("definition of ", ""),
];
/// Question shapes that count only when a term follows: "what is my seal" is a setup question.
const TERM_ASKS: &[&str] = &["what is ", "whats ", "what s ", "what are ", "explain ", "tell me about ", "what is meant by "];
/// Shapes that name one thing: "what is X", "what does X do".
const IS_ASKS: &[&str] = &["what is ", "whats ", "what s ", "what are "];
const DO_ASKS: &[(&str, &str)] = &[("what does ", " do"), ("what do ", " do"), ("what does ", " mean"), ("what do ", " mean")];
const TAILS: &[&str] = &[" in leko", " please", " again", " exactly", " here", " for me"];
const ARTICLES: &[&str] = &["the word ", "a ", "an ", "the ", "my ", "your "];
const PRONOUNS: &[&str] = &["it", "that", "this", "those", "these", "them", "you", "i"];

fn trim_tails(mut words: &str) -> &str {
    let mut changed = true;
    while changed {
        changed = false;
        for tail in TAILS {
            if let Some(rest) = words.strip_suffix(tail) {
                words = rest;
                changed = true;
            }
        }
    }
    ARTICLES.iter().find_map(|a| words.strip_prefix(a)).unwrap_or(words).trim()
}

/// What a term question asks about: the term, or the unknown word when the shape allows one.
pub enum Asked {
    Term(&'static Term),
    Unknown(String),
}

/// Reads a term question from plain words. None when the sentence is not one.
pub fn asked(plain: &str) -> Option<Asked> {
    let text = plain.strip_prefix("maeve ").unwrap_or(plain);
    let text = text.strip_prefix("can you ").unwrap_or(text);
    for (head, tail) in OPEN_ASKS {
        let Some(rest) = text.strip_prefix(head) else { continue };
        let Some(rest) = rest.strip_suffix(tail).or_else(|| rest.strip_suffix(&format!("{tail} in leko"))) else { continue };
        let word = trim_tails(rest);
        if let Some(term) = terms::named(word) {
            return Some(Asked::Term(term));
        }
        let count = word.split(' ').filter(|w| !w.is_empty()).count();
        if (1..=3).contains(&count) && !PRONOUNS.contains(&word) {
            return Some(Asked::Unknown(word.to_string()));
        }
        return None;
    }
    TERM_ASKS
        .iter()
        .find_map(|head| text.strip_prefix(head))
        .filter(|rest| !rest.starts_with("my ") && !rest.starts_with("your "))
        .and_then(|rest| terms::named(trim_tails(rest)))
        .map(Asked::Term)
}

/// The words X of "what is X" or "what does X do", up to four words and not a pronoun.
pub fn subject(plain: &str) -> Option<String> {
    let text = plain.strip_prefix("maeve ").unwrap_or(plain);
    let text = text.strip_prefix("can you ").unwrap_or(text);
    let rest = IS_ASKS
        .iter()
        .find_map(|head| text.strip_prefix(head))
        .or_else(|| DO_ASKS.iter().find_map(|(head, tail)| text.strip_prefix(head)?.strip_suffix(tail)))?;
    let word = trim_tails(rest);
    let count = word.split(' ').filter(|w| !w.is_empty()).count();
    ((1..=4).contains(&count) && !PRONOUNS.contains(&word)).then(|| word.to_string())
}

/// True when the sentence asks what some word is, and that word is no term and no installed app.
pub fn is_unknown_subject(plain: &str, apps: &[InstalledApp]) -> bool {
    let Some(word) = subject(plain) else { return false };
    terms::named(&word).is_none() && !matches!(find(&answer_query(&word), apps), Found::One(_))
}

/// "Flux is not a Leko word. I can explain target, schedule, ..."
pub fn unknown(word: &str) -> String {
    format!("{} is not a Leko word. I can explain {}.", capitalized(word), terms::term_list())
}

/// The definition from the term file, the same for every setup.
pub fn explain(term: &Term) -> String {
    term.spoken.clone()
}

/// Words that set two terms side by side.
const COMPARES: &[&str] = &[" versus ", " vs ", " difference between ", " compared to ", " different from ", " differ from "];

/// The two terms a comparing question names ("what is a seal versus a pass"). None when the
/// sentence does not compare, or names fewer than two terms.
pub fn asked_two(plain: &str) -> Option<[&'static Term; 2]> {
    let padded = format!(" {plain} ");
    if !COMPARES.iter().any(|shape| padded.contains(shape)) {
        return None;
    }
    let mut named = terms::mentioned(plain).into_iter();
    Some([named.next()?, named.next()?])
}

/// Both meanings in two sentences: the first sentence of each term's definition.
pub fn explain_two(pair: [&Term; 2]) -> String {
    let first = |term: &Term| term.spoken.split_inclusive(". ").next().unwrap_or_default().trim().to_string();
    format!("{} {}", first(pair[0]), first(pair[1]))
}

/// The installed app a "what is X" sentence names; a tie or no match is None.
pub fn app_named(plain: &str, apps: &[InstalledApp]) -> Option<InstalledApp> {
    let word = subject(plain)?;
    if terms::named(&word).is_some() {
        return None;
    }
    match find(&answer_query(&word), apps) {
        Found::One(app) => Some(app.clone()),
        _ => None,
    }
}

/// What Leko knows about an installed app from this Mac alone: it is an app, whether it runs,
/// whether a rule covers it, that Leko does not know what apps do, and how to make a rule.
pub fn app_status(app: &InstalledApp, snap: &LiveSetupSnapshot) -> String {
    let holds = |on: bool| !app.bundle_id.is_empty() && snap.rules.iter().any(|v| v.enabled == on && v.apps.contains(&app.bundle_id));
    let name = app.name.as_str();
    let mut said = vec![
        spec::say("terms.app_is", &[("app", name)]),
        spec::say(if app.running { "terms.app_running" } else { "terms.app_not_running" }, &[]),
    ];
    if !holds(true) && holds(false) {
        // A saved rule that is off still exists, so no new rule is offered.
        said.push(spec::say("terms.app_rule_off", &[]));
        return said.join(" ");
    }
    said.push(spec::say(if holds(true) { "terms.app_covered" } else { "terms.app_not_covered" }, &[]));
    said.push(spec::say("terms.app_make_rule", &[("app", name)]));
    said.join(" ")
}
