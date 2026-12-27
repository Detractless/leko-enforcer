//! The review stage that ends a guided setup. Every question is answered, nothing is saved yet:
//! Save Rule saves once, Add Seal and Add Pass save first and then ask their own questions, and
//! Cancel drops the draft and writes nothing.

use super::card_payloads::outcome_card;
use crate::dialog::actions::apply_rule::{self, draft_targets};
use crate::dialog::actions::confirm_steps;
use crate::dialog::actions::turn_steps::TurnIn;
use crate::dialog::actions::DialogueFrame;
use crate::dialog::block_step::{is_no, is_yes};
use crate::dialog::rule_draft::RuleDraft;
use crate::dialog::spec;
use crate::dialog::spec::dialogue_flow::ask;

/// Words that drop the draft.
const CANCEL: &[&str] = &["cancel", "never mind", "nevermind", "discard"];
/// The words that act on a review or saved-rule card, and the small words that may stand around
/// them in a short command ("save it and add a seal", "add a pass please").
const ACTS: &[&str] = &["save", "seal", "pass", "passes", "cancel", "discard", "nevermind"];
const AROUND: &[&str] = &[
    "please", "it", "the", "rule", "this", "that", "and", "add", "a", "an", "yes", "ok", "okay", "go", "ahead", "just", "also", "then",
    "now", "with", "too", "to", "one", "i", "want", "would", "like", "lets", "let", "s", "me", "give", "put", "on", "for", "can", "you",
    "could", "we", "my", "id", "d", "need", "have", "get", "use", "both", "thanks", "new",
];

/// True when `said` is a command for the card and nothing else: one of the acting words with only
/// small words around it. "I am not sure about the seal" is a sentence, so it acts on nothing.
pub fn short_command(said: &str) -> bool {
    let said = said.replace("never mind", "nevermind");
    let acts = |word: &str| ACTS.contains(&word);
    said.split(' ').any(acts) && said.split(' ').all(|word| acts(word) || AROUND.contains(&word))
}

/// Opens the review of a draft whose questions are all answered.
pub fn open(frame: &mut DialogueFrame, mut draft: RuleDraft) -> String {
    draft.returning = false;
    let target = draft_targets(&draft);
    frame.draft = Some(draft);
    frame.misses = 0;
    ask(frame, "review_rule", &[("target", &target)])
}

/// True when `said` holds the words `phrase`.
fn says(said: &str, phrase: &str) -> bool {
    format!(" {said} ").contains(&format!(" {phrase} "))
}

/// The answer to the review question: one of its four chips, said or tapped.
pub fn answer(frame: &mut DialogueFrame, said: &str, input: &TurnIn) -> Option<String> {
    let draft = frame.draft.clone().filter(|draft| !draft.is_applied())?;
    frame.open = None;
    // The user's own "yes" or "no" answers the draft a picked model made.
    let by_model = draft.asked_by_model;
    // A word of the card acts in a short command only, never from inside a sentence.
    let short = short_command(said);
    if (short && CANCEL.iter().any(|word| says(said, word))) || (by_model && is_no(said)) {
        frame.draft = None;
        frame.misses = 0;
        let text = spec::say("outcome.cancelled_setup", &[]);
        frame.payload = Some(outcome_card("x", &text));
        frame.next_open = Some("outcome_cancel".to_string());
        return Some(text);
    }
    let seal = short && says(said, "seal");
    let pass = short && says(said, "pass");
    if !(seal || pass || (short && says(said, "save")) || (by_model && is_yes(said))) {
        frame.draft = Some(draft.clone());
        if frame.misses >= 1 {
            frame.misses = 0;
            return None;
        }
        frame.misses += 1;
        return Some(ask(frame, "review_rule", &[("target", &draft_targets(&draft))]));
    }
    frame.misses = 0;
    frame.draft = None;
    // A model's routine is said with its days and hours, so a wrong one is heard at once.
    let routine = by_model.then(|| draft.routine.clone()).flatten();
    let mut saved = apply_rule::apply(frame, draft, input.rules_path, &input.now);
    if let Some((days, window)) = routine {
        let words = crate::harness::rule_lines::routine_words(&days, std::slice::from_ref(&window));
        saved = saved.replace(&spec::say("rules.span.routine", &[]), &words);
    }
    if !frame.draft.as_ref().is_some_and(RuleDraft::is_applied) {
        return Some(saved);
    }
    if seal {
        return Some(confirm_steps::ask_seal(frame, "", &[], &input.snap(), &input.now));
    }
    if pass {
        return Some(ask(frame, "ask_pass_kind", &[]));
    }
    Some(saved)
}
