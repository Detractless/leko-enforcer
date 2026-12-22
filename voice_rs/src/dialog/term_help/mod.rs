//! Help that is about Leko itself: what a Leko word means, what Maeve can do, practical focus
//! help and a calm reply to a craving. Each reply is built from the live setup and never invents
//! a meaning or a rule.

pub mod capability;
pub mod explain;
pub mod focus_offer;
pub mod terms;
pub mod urge_reply;

use crate::dialog::actions::turn_steps::TurnIn;
use crate::dialog::actions::DialogueFrame;
use crate::dialog::block_step::plain;
use crate::dialog::rule_edit::resume_chip;
use crate::dialog::spec;

use explain::Asked;

/// A question about available explanations is a glossary request even without a named term.
pub fn catalog_question(text: &str) -> bool {
    let said = plain(text);
    let words: Vec<_> = said.split_whitespace().collect();
    words.first() == Some(&"what") && words.contains(&"explain")
        && words.iter().any(|word| matches!(*word, "terms" | "else" | "words"))
}

/// True for a plain question about one Leko word ("What is target?"). It is explained even when
/// a setup question is open, so a tapped word never counts as the answer to that question.
pub fn asks_term(text: &str) -> bool {
    matches!(explain::asked(&plain(text)), Some(Asked::Term(_)))
}

/// A reply before routing when the sentence clearly asks about a Leko word, what Maeve can do,
/// focus help, or is a craving for a site. None leaves the sentence to the router.
pub fn answer(frame: &mut DialogueFrame, input: &TurnIn) -> Option<String> {
    let said = plain(input.text);
    let asked = explain::asked(&said);
    if let Some(Asked::Term(term)) = asked {
        return Some(resume_chip::offer(frame, explain::explain(term), input));
    }
    let snap = input.snap();
    // A factual question about an app uses the local app catalog before any draft slots.
    if let Some(app) = explain::app_named(&said, &snap.apps) {
        return Some(explain::app_status(&app, &snap));
    }
    if let Some(Asked::Unknown(word)) = asked {
        return Some(explain::unknown(&word));
    }
    if capability::asks(&said) {
        return Some(capability::reply());
    }
    if let Some(reply) = urge_reply::answer(frame, &said, &snap, &input.now) {
        return Some(reply);
    }
    // "Block YouTube, I keep getting distracted" is a block request, left to the router.
    let request = said.split(' ').any(|w| matches!(w, "block" | "unblock" | "seal" | "pass"));
    (!request && focus_offer::asks(&said)).then(|| focus_offer::offer(frame, &snap))
}

/// The reply for a help label the router chose, built from the setup where it can be.
pub fn label_reply(label: &str, frame: &mut DialogueFrame, input: &TurnIn) -> String {
    let said = plain(input.text);
    let snap = input.snap();
    match label {
        "ask_capability" => capability::reply(),
        "explain_term" => match explain::asked(&said) {
            Some(Asked::Term(term)) => resume_chip::offer(frame, explain::explain(term), input),
            _ => match terms::mentioned(&said).into_iter().next() {
                Some(term) => resume_chip::offer(frame, explain::explain(term), input),
                // The menu opens only for "what terms can you explain"; a "what is X" about
                // some other word never gets it.
                None if explain::subject(&said).is_some() => crate::dialog::spec::spec_wording::boundary::unsupported_reply(input.text),
                None => crate::dialog::spec::dialogue_flow::ask(frame, "ask_term", &[]),
            },
        },
        // "I might want to limit my usage for something" asks for a rule, not for sites to
        // block: the offer would name sites the user never said.
        "practical_focus_help" if !focus_offer::asks(&said) && said.split(' ').any(|w| matches!(w, "limit" | "block" | "restrict" | "rule")) => {
            frame.draft = Some(Default::default());
            crate::dialog::spec::dialogue_flow::ask(frame, "ask_target_kind", &[])
        }
        "practical_focus_help" => focus_offer::offer(frame, &snap),
        // The calm line is for venting only; a chat turn with no topic gets the plain fallback.
        "coaching_or_venting" => spec::say("general.coaching", &[]),
        _ => spec::say("general.all_clear", &[]),
    }
}
