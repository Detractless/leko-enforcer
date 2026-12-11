//! "What does seal mean?": the term's spoken definition from the term file, then one short
//! sentence naming a real example from the setup when there is one. A word that is not one of
//! the seven gets a plain "not a Leko word" and the list, never a made up meaning.

use leko_core::domain::ProofNow;
use leko_core::models::Pass;

use super::terms::{self, Term, TERM_LIST};
use crate::dialog::actions::{capitalized, joined, rule_targets};
use crate::dialog::setup::rule_view::{clock_time, pack_words, with_article};
use crate::dialog::setup::{LiveSetupSnapshot, RuleView};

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
    TERM_ASKS.iter().find_map(|head| text.strip_prefix(head)).and_then(|rest| terms::named(trim_tails(rest))).map(Asked::Term)
}

/// "Flux is not a Leko word. I can explain target, schedule, ..."
pub fn unknown(word: &str) -> String {
    format!("{} is not a Leko word. I can explain {TERM_LIST}.", capitalized(word))
}

/// The definition, then one example from the setup when it has one.
pub fn explain(term: &Term, snap: &LiveSetupSnapshot, now: &ProofNow) -> String {
    match example(&term.id, snap, now) {
        Some(sentence) => format!("{} {sentence}", term.spoken),
        None => term.spoken.clone(),
    }
}

/// "YouTube" for "Block YouTube", so the example reads "Your YouTube rule".
fn short(view: &RuleView) -> &str {
    view.name.strip_prefix("Block ").unwrap_or(&view.name)
}

fn first<'a>(snap: &'a LiveSetupSnapshot, keep: impl Fn(&RuleView) -> bool) -> Option<&'a RuleView> {
    snap.rules.iter().filter(|v| keep(v)).min_by_key(|v| !v.enabled)
}

/// One short sentence about a real rule for `id`, or None when the setup has no example.
pub fn example(id: &str, snap: &LiveSetupSnapshot, now: &ProofNow) -> Option<String> {
    if snap.unreadable {
        return None;
    }
    match id {
        "target" => {
            let view = first(snap, |v| matches!(v.kind, "websites" | "apps" | "pack" | "custom"))?;
            let mut sites = view.sites.clone();
            sites.extend(view.sections.iter().cloned());
            let what = if view.kind == "websites" { joined(&sites) } else { rule_targets(view, snap) };
            Some(format!("Your {} rule's target is {what}.", short(view)))
        }
        "schedule" => {
            let view = first(snap, |_| true)?;
            let when = match (view.schedule_kind, view.ends_at) {
                ("one_time", Some(end)) => format!("ends at {}", clock_time(end, now)),
                ("routine", _) => "is a weekly routine".to_string(),
                ("pomodoro", _) => "is a Pomodoro".to_string(),
                _ => "is always on".to_string(),
            };
            Some(format!("Your {} rule's schedule {when}.", short(view)))
        }
        "seal" => {
            let view = first(snap, |v| v.seal_kind != "no seal")?;
            Some(format!("Your {} rule has {}.", short(view), with_article(view.seal_kind)))
        }
        "pass" => {
            if let Some(view) = first(snap, |v| v.pass_ends.is_some()) {
                let end = view.pass_ends.map(|t| clock_time(t, now)).unwrap_or_default();
                return Some(format!("Your {} rule is on a pass until {end}.", short(view)));
            }
            let view = first(snap, |v| v.rule.pass != Pass::NoPass)?;
            Some(format!("Your {} rule lets you earn a pass.", short(view)))
        }
        "policy_pack" => {
            let view = first(snap, |v| v.kind == "pack")?;
            let state = if view.enabled { "on" } else { "off" };
            Some(format!("Your {} policy pack is {state}.", pack_words(view.pack.as_deref().unwrap_or(""))))
        }
        "custom_rule" => {
            let view = first(snap, |v| v.kind == "custom")?;
            Some(format!("Your {} custom rule blocks anything about {}.", view.name, view.custom.as_deref().unwrap_or("")))
        }
        "pomodoro" => {
            let view = first(snap, |v| v.schedule_kind == "pomodoro")?;
            Some(format!("Your {} rule runs on a Pomodoro schedule.", short(view)))
        }
        _ => None,
    }
}
