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
use crate::dialog::spec;

use explain::Asked;

/// A reply before routing when the sentence clearly asks about a Leko word, what Maeve can do,
/// focus help, or is a craving for a site. None leaves the sentence to the router.
pub fn answer(frame: &mut DialogueFrame, input: &TurnIn) -> Option<String> {
    let said = plain(input.text);
    if let Some(asked) = explain::asked(&said) {
        let snap = input.snap();
        return Some(match asked {
            Asked::Term(term) => explain::explain(term, &snap, &input.now),
            Asked::Unknown(word) => explain::unknown(&word),
        });
    }
    if capability::asks(&said) {
        return Some(capability::reply(&input.snap()));
    }
    let snap = input.snap();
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
        "ask_capability" => capability::reply(&snap),
        "explain_term" => match explain::asked(&said) {
            Some(Asked::Term(term)) => explain::explain(term, &snap, &input.now),
            _ => match terms::mentioned(&said).into_iter().next() {
                Some(term) => explain::explain(term, &snap, &input.now),
                None => crate::dialog::spec::dialogue_flow::ask(frame, "ask_term", &[]),
            },
        },
        "practical_focus_help" => focus_offer::offer(frame, &snap),
        _ => spec::say("general.coaching", &[]),
    }
}
