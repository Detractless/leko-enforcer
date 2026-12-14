//! A `footer_targets` line fills the target draft with 1 to 50 picked ids in one turn. An id that
//! matches a listed app is that app; any other id is read as a typed name, exactly like a name
//! typed into the question.

use super::card_payloads::app_id;
use crate::dialog::actions::turn_steps::TurnIn;
use crate::dialog::actions::DialogueFrame;
use crate::dialog::candidates::site_list;
use crate::dialog::rule_draft::RuleDraft;
use crate::dialog::slots::read_aim;
use crate::dialog::spec;
use crate::dialog::spec::dialogue_flow::{draft_of, finish_pick};

/// The most ids one line may carry.
pub const MAX_IDS: usize = 50;

/// Adds the apps `ids` name to `draft`, each app once.
fn fill_apps(draft: &mut RuleDraft, ids: &[String], input: &TurnIn) {
    let catalog = input.apps.apps();
    for id in ids {
        let found = match catalog.iter().find(|app| &app_id(app) == id) {
            Some(app) => vec![app.clone()],
            None => read_aim(id, &catalog).apps,
        };
        for app in found {
            if !draft.apps.iter().any(|have| have.bundle_id == app.bundle_id) {
                draft.apps.push(app);
            }
        }
    }
}

/// Adds the sites `ids` name to `draft`, each site once.
fn fill_sites(draft: &mut RuleDraft, ids: &[String]) {
    for id in ids {
        for site in site_list::typed(id).0 {
            if !draft.sites.contains(&site) {
                draft.sites.push(site);
            }
        }
    }
}

/// The turn of a `footer_targets` line, when one was held and its node is the open one. None when
/// no line is held; a line that names nothing findable asks the same question again.
pub fn take(frame: &mut DialogueFrame, input: &TurnIn) -> Option<String> {
    let ids = frame.targets_in.take()?;
    let node = frame.open.clone().filter(|node| matches!(node.as_str(), "pick_app" | "pick_site"))?;
    if ids.is_empty() || ids.len() > MAX_IDS {
        return None;
    }
    let mut draft = draft_of(frame);
    let before = (draft.apps.len(), draft.sites.len());
    match node.as_str() {
        "pick_app" => fill_apps(&mut draft, &ids, input),
        _ => fill_sites(&mut draft, &ids),
    }
    if (draft.apps.len(), draft.sites.len()) == before {
        frame.draft = Some(draft);
        frame.next_open = Some(node);
        return Some(spec::say("card.no_targets_found", &[]));
    }
    Some(finish_pick(frame, draft, input))
}
