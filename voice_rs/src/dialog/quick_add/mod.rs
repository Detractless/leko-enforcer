//! Quick add from the tab in front: "Block this tab for an hour" saves one website rule at once and
//! "Add this site to Social" adds the site to a rule through the edit gate. The site is read from the
//! daemon's last judged page, and only while a browser is the front app. When no site can be told,
//! the turn falls back to the normal site question and saves nothing. Speech, typing and picks
//! all reach this through the one turn path.

pub mod active_site;
pub mod add_to_rule;
pub mod ask_reader;
pub mod block_tab;

use super::actions::turn_steps::TurnIn;
use super::actions::DialogueFrame;
use super::rule_draft::RuleDraft;
use super::spec::dialogue_flow::ask;
use ask_reader::Ask;

/// The reply to a quick-add sentence, or None when the words are about anything else. A run with
/// no rules path keeps its normal turn.
pub fn answer(frame: &mut DialogueFrame, input: &TurnIn) -> Option<String> {
    if input.rules_path.as_os_str().is_empty() {
        return None;
    }
    let asked = ask_reader::read(input.text)?;
    frame.pending_question = None;
    frame.draft = None;
    let Some(domain) = active_site::domain() else {
        frame.draft = Some(RuleDraft::default());
        return Some(ask(frame, "pick_site", &[]));
    };
    Some(match asked {
        Ask::Block { rest } => block_tab::run(frame, input, &rest, &domain),
        Ask::Add { rule } => add_to_rule::run(frame, input, &rule, &domain),
    })
}
