//! "What does seal mean?": the term's spoken definition from the term file, then one short
//! sentence naming a real example from the setup when there is one. A word that is not one of
//! the term file gets a plain "not a Leko word" and the list, never a made up meaning.

use leko_core::domain::ProofNow;
use leko_core::models::Pass;

use leko_core::models::{Penalty, UsageLimit};

use super::terms::{self, Term};
use crate::dialog::actions::{capitalized, joined, rule_targets};
use crate::dialog::setup::rule_view::{clock_time, pack_words, with_article};
use crate::dialog::setup::{LiveSetupSnapshot, RuleView};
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
    format!("{} is not a Leko word. I can explain {}.", capitalized(word), terms::term_list())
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

/// "Your Reddit rule uses it." for the first rule that `keep` accepts.
fn uses(snap: &LiveSetupSnapshot, keep: impl Fn(&RuleView) -> bool) -> Option<String> {
    let view = first(snap, keep)?;
    Some(spec::say("terms.example_uses", &[("rule", short(view))]))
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
            Some(spec::say("terms.example_target", &[("rule", &short(view)), ("target", &what)]))
        }
        "schedule" => {
            let view = first(snap, |_| true)?;
            let when = match (view.schedule_kind, view.ends_at) {
                ("one_time", Some(end)) => spec::say("terms.when_ends", &[("time", &clock_time(end, now))]),
                ("routine", _) => spec::say("terms.when_routine", &[]),
                ("pomodoro", _) => spec::say("terms.when_pomodoro", &[]),
                _ => spec::say("terms.when_always", &[]),
            };
            Some(spec::say("terms.example_schedule", &[("rule", &short(view)), ("when", &when)]))
        }
        "countdown_seal" => uses(snap, |v| v.seal_kind == "countdown seal"),
        "seal" => {
            let view = first(snap, |v| v.seal_kind != "no seal")?;
            Some(spec::say("terms.example_seal", &[("rule", &short(view)), ("seal", &with_article(view.seal_kind))]))
        }
        "pass" | "earn_pass" => {
            if let Some(view) = first(snap, |v| v.pass_ends.is_some()) {
                let end = view.pass_ends.map(|t| clock_time(t, now)).unwrap_or_default();
                return Some(spec::say("terms.example_pass_active", &[("rule", &short(view)), ("time", &end)]));
            }
            let view = first(snap, |v| v.rule.pass != Pass::NoPass)?;
            Some(spec::say("terms.example_pass_earn", &[("rule", &short(view))]))
        }
        "penalty" | "force_close_penalty" => uses(snap, |v| v.rule.penalty == Some(Penalty::ForceClosePenalty)),
        "whole_device" => uses(snap, |v| v.kind == "device"),
        "time_based" => uses(snap, |_| true),
        "usage_based" => uses(snap, |v| v.rule.schedule.usage_based.is_some()),
        "time_limit" => uses(snap, |v| matches!(v.rule.schedule.usage_based, Some(UsageLimit::TimeLimit { .. }))),
        "session_limit" => uses(snap, |v| matches!(v.rule.schedule.usage_based, Some(UsageLimit::SessionLimit { .. }))),
        "specific_apps" => uses(snap, |v| v.kind == "apps"),
        "allow_only_apps" => uses(snap, |v| v.kind == "allow_only_apps"),
        "specific_websites" => uses(snap, |v| v.kind == "websites"),
        "allow_only_websites" => uses(snap, |v| v.kind == "allow_only_websites"),
        "always_on_schedule" => uses(snap, |v| v.schedule_kind == "always"),
        "one_time_schedule" => uses(snap, |v| v.schedule_kind == "one_time"),
        "routine_schedule" => uses(snap, |v| v.schedule_kind == "routine"),
        "topic_detected_websites" => {
            let view = first(snap, |v| v.kind == "pack")?;
            let state = spec::say(if view.enabled { "terms.state_on" } else { "terms.state_off" }, &[]);
            let pack = pack_words(view.pack.as_deref().unwrap_or(""));
            Some(spec::say("terms.example_pack", &[("pack", &pack), ("state", &state)]))
        }
        "custom_website_rule" => {
            let view = first(snap, |v| v.kind == "custom")?;
            let topic = view.custom.as_deref().unwrap_or("");
            Some(spec::say("terms.example_custom", &[("rule", &view.name), ("topic", topic)]))
        }
        "pomodoro_schedule" => {
            let view = first(snap, |v| v.schedule_kind == "pomodoro")?;
            Some(spec::say("terms.example_pomodoro", &[("rule", &short(view))]))
        }
        _ => None,
    }
}
