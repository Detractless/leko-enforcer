//! Reads the answer to pick_site, pick_app, pick_pack and speak_custom. A name said or typed
//! answers exactly like a tapped option, and leads on to the schedule question.

use leko_core::models::{PackKind, POLICY_PACKS};

use super::{draft_of, miss, target_slot};
use crate::dialog::actions::apply_block;
use crate::dialog::actions::turn_steps::TurnIn;
use crate::dialog::actions::DialogueFrame;
use crate::dialog::block_draft::BlockDraft;
use crate::dialog::block_sites::named_sites;
use crate::dialog::candidates::{site_list, topic_list, Candidates};
use crate::dialog::spec;
use crate::dialog::slots::{read_aim, read_span, Span};
use crate::dialog::spec::dialogue_flow::ask;

/// What an answer added to the draft.
#[derive(PartialEq)]
enum Filled {
    Nothing,
    /// Something was named: a spoken site, an app, a pack or a topic.
    Plain,
    /// Real site domains were given, so the schedule question names them as written.
    Listed,
}

/// Words that start a question, which is never the name of an app.
const QUESTION_WORDS: &[&str] = &["what", "which", "who", "how", "why", "when", "where", "can", "could", "do", "does", "is", "are"];

/// True when `text` is short enough to be the name of an app that was typed or said.
fn looks_like_name(text: &str) -> bool {
    let words: Vec<&str> = text.split_whitespace().collect();
    let first = words.first().map(|w| w.to_lowercase()).unwrap_or_default();
    (1..=4).contains(&words.len()) && !QUESTION_WORDS.contains(&first.as_str()) && text.chars().any(char::is_alphanumeric)
}

/// The block pack ids named in `text`, by spoken name, display name or id.
fn named_packs(text: &str) -> Vec<String> {
    let lower = text.to_lowercase();
    POLICY_PACKS
        .iter()
        .filter(|pack| pack.kind == PackKind::Block)
        .filter(|pack| {
            lower.contains(&pack.spoken.to_lowercase())
                || lower.contains(&pack.display_name().to_lowercase())
                || lower.contains(&pack.id.replace('_', " "))
        })
        .map(|pack| pack.id.to_string())
        .collect()
}

/// The sites an answer to `pick_site` names: a tab option, a list of domains, or spoken names.
fn fill_sites(draft: &mut BlockDraft, tabs: &Candidates, input: &TurnIn) -> Filled {
    let tab = spec::node("pick_site").and_then(|node| tabs.pick(&node, input.text, &named_sites(input.text)));
    let (sites, listed) = match tab {
        Some(domain) => (vec![domain], true),
        None => site_list::typed(input.text),
    };
    for site in &sites {
        if !draft.sites.contains(site) {
            draft.sites.push(site.clone());
        }
    }
    match (sites.is_empty(), listed) {
        (true, _) => Filled::Nothing,
        (false, true) => Filled::Listed,
        (false, false) => Filled::Plain,
    }
}

/// Adds what `text` names to `draft` for the open node.
fn fill_draft(draft: &mut BlockDraft, node: &str, tabs: &Candidates, input: &TurnIn) -> Filled {
    let found = match node {
        "pick_site" => return fill_sites(draft, tabs, input),
        "pick_app" => {
            let aim = read_aim(input.text, &input.apps.apps());
            let found = !aim.apps.is_empty() || aim.clash.is_some();
            draft.apps.extend(aim.apps);
            if let Some((app, _)) = aim.clash {
                draft.apps.push(app);
            }
            found
        }
        "pick_topic" => {
            let packs = named_packs(input.text);
            for pack in &packs {
                if !draft.packs.contains(pack) {
                    draft.packs.push(pack.clone());
                }
            }
            if packs.is_empty() {
                draft.topics.extend(topic_list::parse(input.text, true));
            }
            !packs.is_empty() || !draft.topics.is_empty()
        }
        _ => {
            draft.topics.extend(topic_list::parse(input.text, true));
            !draft.topics.is_empty()
        }
    };
    if found {
        Filled::Plain
    } else {
        Filled::Nothing
    }
}

/// The answer to `node`, or None after the second miss.
pub fn answer(frame: &mut DialogueFrame, node: &str, input: &TurnIn) -> Option<String> {
    let tabs = frame.candidates.clone();
    let mut draft = draft_of(frame);
    let filled = fill_draft(&mut draft, node, &tabs, input);
    if filled == Filled::Nothing {
        frame.draft = Some(draft);
        if node == "pick_app" && looks_like_name(input.text) {
            // A name that is not in the app catalog is said back, and the question stays open.
            frame.next_open = Some(node.to_string());
            return Some(spec::say("errors.unknown_app", &[("name", input.text.trim())]));
        }
        return miss(frame, node, &[]);
    }
    Some(finish(frame, draft, input, filled == Filled::Listed))
}

/// The pick question a sentence already answers while `kind` is open ("Reddit", "YouTube
/// Shorts for two hours"): a pack or site for websites, an app for apps, any of them for the
/// target question. The answer then skips straight past the kind and pick rungs.
pub fn named_pick(kind: &str, input: &TurnIn) -> Option<&'static str> {
    let picks: &[&'static str] = match kind {
        "ask_website_kind" => &["pick_topic", "pick_site"],
        "ask_app_kind" => &["pick_app"],
        "ask_target_kind" => &["pick_topic", "pick_site", "pick_app"],
        _ => &[],
    };
    let none = Candidates::default();
    picks.iter().copied().find(|&node| match node {
        "pick_topic" => !named_packs(input.text).is_empty(),
        _ => fill_draft(&mut BlockDraft::default(), node, &none, input) != Filled::Nothing,
    })
}

/// The target is known: apply when the sentence has a length, else ask for the schedule. A list
/// of real domains is named as the short list.
fn finish(frame: &mut DialogueFrame, mut draft: BlockDraft, input: &TurnIn, listed: bool) -> String {
    frame.open = None;
    let span = read_span(input.text, &input.now.moment);
    if matches!(span, Span::Minutes(_) | Span::Until(_) | Span::AlwaysOn) {
        draft.set_span(span);
        return apply_block::apply(frame, draft, input.rules_path, &input.now);
    }
    let slot = if listed { site_list::short_list(&draft.sites) } else { target_slot(&draft) };
    frame.draft = Some(draft);
    ask(frame, "ask_schedule", &[("target", &slot)])
}
