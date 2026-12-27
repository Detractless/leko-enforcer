//! Answers the target, app, website and device questions: each pick, tapped or said, names one
//! rung of the ladder and opens the question of the rung below it.

use leko_core::models::DeviceAction;

use super::ladder::{choose, rest_after};
use super::{ask, draft_of, miss, target_answer};
use crate::dialog::actions::turn_steps::TurnIn;
use crate::dialog::actions::DialogueFrame;
use crate::dialog::rule_form::shortcut;
use crate::dialog::spec;
use crate::dialog::spoken_length::{parse_length, Length};

/// The question that follows a rung, and whether the pick means Allow-Only.
fn next_of(rung: &str) -> Option<(&'static str, bool)> {
    Some(match rung {
        "apps" => ("ask_app_kind", false),
        "websites" => ("ask_website_kind", false),
        "whole_device" => ("ask_device_action", false),
        "specific_apps" => ("pick_app", false),
        "allow_only_apps" => ("pick_app", true),
        "specific_websites" => ("pick_site", false),
        "allow_only_websites" => ("pick_site", true),
        "topic_detected_websites" => ("pick_topic", false),
        "custom_website_rule" => ("speak_custom", false),
        "lock_screen" | "log_off" | "restart" | "shut_down" => ("ask_time_kind", false),
        _ => return None,
    })
}

fn device_of(rung: &str) -> Option<DeviceAction> {
    match rung {
        "lock_screen" => Some(DeviceAction::LockScreen),
        "log_off" => Some(DeviceAction::Logoff),
        "restart" => Some(DeviceAction::Restart),
        "shut_down" => Some(DeviceAction::Shutdown),
        _ => None,
    }
}

/// The answer to a kind question, or None when the sentence is something else.
pub fn answer(frame: &mut DialogueFrame, node_id: &str, input: &TurnIn) -> Option<String> {
    let node = spec::node(node_id)?;
    let picked = choose(&node, node_id, input.text, 3);
    let Some((rung, (next, allow_only))) = picked.and_then(|rung| next_of(&rung).map(|step| (rung, step))) else {
        // A bare name skips to the schedule here; a name with a length is a whole request the
        // usual routing applies (and asks again when the length cannot be read).
        if let Some(pick) = target_answer::named_pick(node_id, input) {
            if parse_length(input.text) == Length::Absent {
                return target_answer::answer(frame, pick, input);
            }
            return None;
        }
        return miss(frame, node_id, &[]);
    };
    let mut draft = draft_of(frame);
    draft.allow_only = allow_only;
    draft.device = device_of(&rung);
    if draft.returning && draft.device.is_some() && draft.is_complete() {
        return Some(super::guided_finish::next(frame, draft, input));
    }
    frame.draft = Some(draft);
    // An app named next to the choice word ("use my sketch pad application") is picked at once.
    // Only the words besides the choice are read, so a choice word is never taken for a name.
    if matches!(next, "ask_app_kind" | "pick_app") {
        let rest = rest_after(input.text, &rung);
        let named = shortcut::with_text(input, &rest);
        if !rest.is_empty() && target_answer::named_pick("ask_app_kind", &named).is_some() {
            return target_answer::answer(frame, "pick_app", &named);
        }
    }
    if next == "pick_app" && input.apps.apps().is_empty() {
        // No apps were found: say so, and the footer offers only "Type app name…".
        frame.next_open = Some(next.to_string());
        return Some(spec::say("errors.no_apps_found", &[]));
    }
    Some(ask(frame, next, &[]))
}
