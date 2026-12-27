//! The old sentence table, the edits the owner approved, and the check that the default words
//! match them.

use leko_voice::dialog::spec;

/// Old location, new key and the sentence as it was, one row per line (from the key map).
const OLD_SENTENCES: &str = include_str!("../fixtures/old_sentences.tsv");

/// Sentences the owner approved to change: (key, old sentence, new sentence).
pub const APPROVED: &[(&str, &str, &str)] = &[
    // FLAG 1: both voice seal paths use one 10 minute countdown (AC-019).
    ("seal.sealed_countdown", "Sealed {name} with a 5-minute countdown.", "Sealed {name} with a 10 minute countdown seal."),
    // AC-017: at most two sentences, so the three sentence reply is joined into two.
    (
        "errors.which_rule",
        "Which rule? Say its site or its name. Nothing changed.",
        "Which rule? Nothing changed, so say its site or its name.",
    ),
    // True ladder: rule names are the plain targets, and the results come from the ladder.
    ("rules.name_sites", "Block {sites}", "{sites}"),
    ("rules.name_apps", "Block the {apps} app", "{apps}"),
    ("custom.list_on", "Custom rules on: {rules}.", "Custom Website Rules: {n} set up. On: {rules}."),
    ("packs.list_on", "Policy packs on: {packs}.", "Topics on: {packs}."),
    // Approved 2026-12-22: a list question is answered by what is saved, not only by what is on.
    ("custom.list_none", "Nothing is on. You have no custom rules turned on.", "You have no Custom Website Rules yet."),
    ("packs.list_none", "Nothing is on. No policy packs are turned on.", "No Topics are on."),
    ("status.list_header", "You have {count} on. {items}.", "You have {count}. On: {items}."),
    ("status.list_none_plain", "You have no rules on right now.", "You have no rules yet."),
    ("general.all_clear", "Everything looks clear right now.", "I couldn't find an answer to that. Try asking about your rules or your usage."),
    ("node.pick_site", "Which website should I block?", "Which websites should I use?"),
    ("node.rule_applied", "Blocked {targets} {span}.", "{result}"),
    ("node.offer_first_rule", "You have no rules yet. Want me to make one?", "You have no rules yet, want me to make one?"), // AC-007 one sentence
    // The term list comes from the term file: the five pillars.
    (
        "terms.menu",
        "I can explain target, schedule, seal, pass, policy pack, custom rule and Pomodoro. Which one?",
        "I can explain rule, target, schedule, penalty, pass and seal. Which one?",
    ),
    // teacher-spec-lock-and-playbook: plain wording, singular counts and no repeated tails.
    ("general.unsupported", "I can't do that yet. I can help with blocking rules, schedules, timers, and passes.", "I'm not built for that. I can help with blocking rules, schedules, timers and passes."),
    ("pill.theme_light", "Switched the pill to light theme.", "Switched to light mode."),
    ("pill.theme_dark", "Switched the pill to dark theme.", "Switched to dark mode."),
    ("pill.anchor_moved", "Moved the pill anchor to {corner}.", "Moved to the {corner}."),
    (
        "pass.needs_focus",
        "No pass for {name} yet: it needs {required} focus seconds and {done} are done.",
        "No pass for {name} yet. It needs {required} of focus, and you have {done} so far.",
    ),
    ("pass.refused", "No pass for {name}: {error}.", "I couldn't give a pass for {name}."),
    ("custom.already_exists", "A rule for {topic} already exists, so nothing changed.", "A rule for {topic} already exists."),
    ("custom.unknown_rule", "I couldn't find that custom rule, so nothing changed.", "I couldn't find that custom rule."),
    (
        "custom.many_match",
        "{count} custom rules match, so nothing changed. Which one: {first} or {second}?",
        "{count} custom rules match. Which one: {first} or {second}?",
    ),
    ("packs.unknown", "I don't know a pack by that name, so nothing changed.", "I don't know a pack by that name."),
    ("packs.not_saved", "{name} isn't saved, so nothing changed.", "{name} isn't saved."),
    ("edit.rule_gone", "That block is gone, so nothing changed.", "That rule is gone."),
    ("errors.no_rule_matches", "No rule matches {site}, so nothing changed.", "No rule matches {site}."),
    ("errors.gone", "That rule is gone, so nothing changed.", "That rule is gone."),
    ("pass.reason_countdown", "its {seconds} second countdown has to run in the leko app.", "its {seconds} second countdown has to run in the Leko app."),
    ("pass.reason_other", "its requirement has to be done in the leko app.", "its requirement has to be done in the Leko app."),
    (
        "unlock.needs_challenge",
        "{name} has a seal that needs a typed check, a password or a verifier, so unlock it in the leko app. Nothing changed.",
        "{name} has a seal that needs a typed check, a password or a verifier, so unlock it in the Leko app. Nothing changed.",
    ),
    ("unlock.step_fallback", "Unlock it in the leko app.", "Unlock it in the Leko app."),
    (
        "errors.by_voice_limits",
        "By voice I can turn a rule on or off, seal it, delete it, ask for its pass or start its countdown unlock. Other changes go through the leko app.",
        "By voice I can turn a rule on or off, seal it, delete it, ask for its pass or start its countdown unlock. Other changes go through the Leko app.",
    ),
    ("terms.term_list", "target, schedule, seal, pass, policy pack, custom rule and Pomodoro", "rule, target, schedule, penalty, pass and seal"),
    // AC-014 (decision T-D7): canonical words, no "policy pack" and no "seal a block".
    ("general.capability_actions", "I can block a site, an app or a policy pack for a set time, seal a block, and check or list your rules.", "I can block apps, websites or the whole device for a set time or on a schedule, seal a rule so it can't be turned off early, list your rules, and show your usage."),
    ("rules.phrase_app", "the {app} app", "the application {app}"), // AC-012
    // Dialog bugfix pass: an app target reads "the application Anki", so "the {target} block" said "the the".
    ("node.confirm_seal_until", "Seal the {target} block until {time}? You won't be able to turn it off or delete it before then.", "Seal the rule for {target} until {time}? You won't be able to turn it off or delete it before then."),
    ("node.confirm_seal_countdown", "Seal the {target} block with a 10 minute countdown seal? Turning it off would then take a 10 minute wait.", "Seal the rule for {target} with a 10 minute countdown seal? Turning it off would then take a 10 minute wait."),
    // model-hears-everything AC-018: a thing the user sets up is a rule, never "a block".
    ("rules.not_made", "I couldn't make that block, so nothing was saved.", "I couldn't make that rule, so nothing was saved."),
    ("node.confirm_delete", "Delete the {target} rule? {Target} will be open again right away.", "Delete the rule for {target}? {Target} will be open again right away."),
];

/// Keys of the default words whose sentence is not today's sentence and not an approved edit.
pub fn old_sentence_problems() -> Vec<String> {
    let words = spec::default_spec();
    let mut problems = Vec::new();
    let mut seen = 0;
    for row in OLD_SENTENCES.lines() {
        let [key, location, old] = row.splitn(3, '\t').collect::<Vec<_>>()[..] else {
            problems.push(format!("bad row: {row}"));
            continue;
        };
        seen += 1;
        let wanted = APPROVED.iter().find(|(k, was, _)| *k == key && *was == old).map_or(old, |(_, _, new)| *new);
        if let Some(id) = key.strip_prefix("node.") {
            match words.nodes.get(id) {
                Some(node) if node.say == wanted => {}
                other => problems.push(format!("{key} ({location}): wanted `{wanted}`, the default says {:?}", other.map(|n| &n.say))),
            }
            continue;
        }
        if key == "(retired)" {
            let alive = words.texts.values().chain(words.nodes.values().map(|n| &n.say)).any(|text| text == old);
            if alive {
                problems.push(format!("retired sentence is still in the default: {old}"));
            }
            continue;
        }
        if key.starts_with("option_sets.") {
            continue;
        }
        match words.texts.get(key) {
            Some(text) if text == wanted => {}
            Some(text) => problems.push(format!("{key} ({location}): wanted `{wanted}`, the default says `{text}`")),
            None => problems.push(format!("{key} ({location}) is missing from the default")),
        }
    }
    for (key, old, new) in APPROVED {
        if !OLD_SENTENCES.lines().any(|row| row.starts_with(&format!("{key}\t")) && row.ends_with(old)) {
            problems.push(format!("approved edit {key} does not match a row of the old sentences"));
        }
        let now = match key.strip_prefix("node.") {
            Some(id) => words.nodes.get(id).map(|node| node.say.as_str()),
            None => words.texts.get(*key).map(String::as_str),
        };
        if now != Some(new) {
            problems.push(format!("approved edit {key} is not in the default"));
        }
    }
    assert!(seen > 200, "only {seen} old sentences are in the table");
    problems
}
