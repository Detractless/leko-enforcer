//! Reads the answer to pick_site, pick_app, pick_pack and speak_custom. A name said or typed
//! answers exactly like a tapped option, and leads on to the schedule question.

use leko_core::models::POLICY_PACKS;

use super::{draft_of, miss, target_slot};
use crate::dialog::actions::apply_block;
use crate::dialog::actions::turn_steps::TurnIn;
use crate::dialog::actions::DialogueFrame;
use crate::dialog::block_draft::BlockDraft;
use crate::dialog::block_sites::named_sites;
use crate::dialog::slots::{read_aim, read_span, Span};
use crate::dialog::spec::dialogue_flow::ask;

/// Words that can open a spoken topic without being part of it.
const LEAD: &[&str] = &["block", "anything", "about", "the", "topic", "a", "custom", "rule", "for"];

/// The policy pack ids named in `text`, by spoken name or id.
fn named_packs(text: &str) -> Vec<String> {
    let lower = text.to_lowercase();
    POLICY_PACKS
        .iter()
        .filter(|pack| lower.contains(&pack.spoken.to_lowercase()) || lower.contains(&pack.id.replace('_', " ")))
        .map(|pack| pack.id.to_string())
        .collect()
}

/// The topic said, with lead words dropped.
fn topic_of(text: &str) -> String {
    let mut words: Vec<&str> = text.split_whitespace().collect();
    while words.first().is_some_and(|w| LEAD.contains(&w.to_lowercase().as_str())) {
        words.remove(0);
    }
    words.join(" ").trim_matches(|c: char| !c.is_alphanumeric()).to_string()
}

/// Adds what `text` names to `draft` for the open node. False when it names nothing.
fn fill_draft(draft: &mut BlockDraft, node: &str, input: &TurnIn) -> bool {
    match node {
        "pick_site" => {
            let sites = named_sites(input.text);
            for site in &sites {
                if !draft.sites.contains(site) {
                    draft.sites.push(site.clone());
                }
            }
            !sites.is_empty()
        }
        "pick_app" => {
            let aim = read_aim(input.text, &input.apps.apps());
            let found = !aim.apps.is_empty() || aim.clash.is_some();
            draft.apps.extend(aim.apps);
            if let Some((app, _)) = aim.clash {
                draft.apps.push(app);
            }
            found
        }
        "pick_pack" => {
            let packs = named_packs(input.text);
            for pack in &packs {
                if !draft.packs.contains(pack) {
                    draft.packs.push(pack.clone());
                }
            }
            !packs.is_empty()
        }
        _ => {
            let topic = topic_of(input.text);
            if !topic.is_empty() {
                draft.topics.push(topic);
            }
            !draft.topics.is_empty()
        }
    }
}

/// The answer to `node`, or None after the second miss.
pub fn answer(frame: &mut DialogueFrame, node: &str, input: &TurnIn) -> Option<String> {
    let mut draft = draft_of(frame);
    if !fill_draft(&mut draft, node, input) {
        frame.draft = Some(draft);
        return miss(frame, node, &[]);
    }
    Some(finish(frame, draft, input))
}

/// True when the sentence already names a site, an app or a pack ("YouTube Shorts for two
/// hours"). Said while the kind question is open, it is a whole request: the usual routing
/// takes it and fills the open draft.
pub fn names_target(input: &TurnIn) -> bool {
    let mut scratch = BlockDraft::default();
    ["pick_site", "pick_app", "pick_pack"].iter().any(|node| fill_draft(&mut scratch, node, input))
}

/// The target is known: apply when the sentence has a length, else ask for the schedule.
fn finish(frame: &mut DialogueFrame, mut draft: BlockDraft, input: &TurnIn) -> String {
    frame.open = None;
    let span = read_span(input.text, &input.now.moment);
    if matches!(span, Span::Minutes(_) | Span::Until(_) | Span::AlwaysOn) {
        draft.set_span(span);
        return apply_block::apply(frame, draft, input.rules_path, &input.now);
    }
    let slot = target_slot(&draft);
    frame.draft = Some(draft);
    ask(frame, "ask_schedule", &[("target", &slot)])
}
