//! Reads the extra words of a one-turn command: "call it NAME", a leading "Minimize" and routine
//! hours such as "weekdays 9 to 5". What is left is the sentence the target and length readers see.
//! A refusal ("no pass, no seal") is one more extra: it is taken out and stores nothing.

use leko_core::models::Penalty;

use crate::dialog::actions::turn_steps::TurnIn;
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
    (before, Some(crate::dialog::spec::dialogue_flow::guided_finish::name_choice(named)))
}

/// A refusal of a seal or a pass: "no pass", "without a seal", "don't seal it", "no pass or seal".
const REFUSAL: &str = concat!(
    r"(?i)\b(?:(?:with|and|but|i)\s+)?",
    r"(?:no|without(?:\s+an?|\s+any)?|(?:don['\u{2019}]?t|do\s+not)(?:\s+(?:want|need|add|use))?(?:\s+an?|\s+any)?)",
    r"\s+(?:pass(?:es)?|seals?)\b",
    r"(?:\s+(?:or|and|nor)\s+(?:(?:no|an?|any)\s+)?(?:pass(?:es)?|seals?)\b)?",
    r"(?:\s+(?:it|this|that|them)\b)?",
);

/// `text` without its refusals, and whether one was said. A new rule has no seal and no pass
/// until one is added, so a refusal stores nothing; the words leave the sentence so that no
/// reader takes "pass" or "seal" for a command. A sentence that is only a refusal comes back empty.
pub fn without_refusals(text: &str) -> (String, bool) {
    static RE: std::sync::OnceLock<Option<regex::Regex>> = std::sync::OnceLock::new();
    let Some(re) = RE.get_or_init(|| regex::Regex::new(REFUSAL).ok()).as_ref().filter(|re| re.is_match(text)) else {
        return (text.to_string(), false);
    };
    let cut = re.replace_all(text, " ");
    // A cut leaves empty clauses and joining words with nothing to join.
    let clauses: Vec<String> = cut
        .split(',')
        .map(|clause| clause.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|clause| !matches!(clause.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase().as_str(), "" | "and" | "or" | "but"))
        .collect();
    (clauses.join(", "), true)
}

/// The same turn with other words.
pub fn with_text<'b>(input: &'b TurnIn<'_>, text: &'b str) -> TurnIn<'b> {
    TurnIn { text, rules_path: input.rules_path, apps: input.apps, now: input.now.clone() }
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

/// A new daily website limit with explicit sites and no seal can go straight to draft review.
/// Reading the target clause alone keeps packs and names in later clauses out of the target.
pub fn explicit_daily_websites(text: &str) -> Option<crate::dialog::rule_draft::RuleDraft> {
    use leko_core::models::{Period, UsageLimit};

    let extras = read(text);
    let rest = extras.rest.trim();
    let lower = rest.to_ascii_lowercase();
    let target_start = ["add a rule for ", "create a rule for ", "make a rule for "]
        .iter()
        .find_map(|prefix| lower.strip_prefix(prefix).map(|_| prefix.len()))?;
    let tail = rest.get(target_start..)?;
    let (target, limit) = tail.split_once(',').or_else(|| {
        [" limited to ", " with a limit of ", " up to "]
            .iter()
            .find_map(|marker| lower[target_start..].find(marker).map(|at| tail.split_at(at)))
    })?;
    let limit_words = crate::dialog::block_step::plain(limit);
    if !limit_words.contains(" per day") || !limit_words.ends_with(" no seal")
        || limit_words.contains(" per week") || limit_words.contains(" per month")
    {
        return None;
    }
    let sites = crate::dialog::block_sites::named_sites(target);
    if sites.is_empty() || target.split_whitespace().any(|word| {
        matches!(word.trim_matches(','), "pack" | "except" | "without" | "excluding")
    }) {
        return None;
    }
    let minutes = crate::dialog::spec::dialogue_flow::value_parse::minutes_up_to(limit, 24 * 60)?;
    Some(crate::dialog::rule_draft::RuleDraft {
        sites,
        usage: Some(UsageLimit::TimeLimit { minutes, period: Period::Daily, sharing: Default::default() }),
        name: extras.name,
        ..Default::default()
    })
}
