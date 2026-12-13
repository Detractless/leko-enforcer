//! The typed or said answer to the app question when no whole app name was in the sentence: a
//! close spelling or an alias finds the app, two near equal apps ask "Which one?", and a name that
//! matches nothing is said back and the list is shown again. `ask_which_app` takes the second try.

use super::target_answer::{finish, looks_like_name};
use super::{ask, draft_of, miss};
use crate::app_catalog::name_match::{answer_query, find, Found};
use crate::dialog::actions::turn_steps::TurnIn;
use crate::dialog::actions::DialogueFrame;
use crate::dialog::setup::InstalledApp;
use crate::dialog::spec;

/// The reply to a name typed at `pick_app`, or None when the text is not a name at all.
pub(super) fn by_name(frame: &mut DialogueFrame, input: &TurnIn) -> Option<String> {
    if !looks_like_name(input.text) {
        return None;
    }
    let query = answer_query(input.text);
    let apps = input.apps.apps();
    match find(&query, &apps) {
        Found::One(app) => Some(take(frame, app.clone(), input)),
        Found::Which(tied) => {
            frame.which_apps = tied.into_iter().cloned().collect();
            Some(ask(frame, "ask_which_app", &[]))
        }
        Found::Nothing => {
            // A name that is no app on this Mac is said back, and the question stays open.
            frame.next_open = Some("pick_app".to_string());
            Some(spec::say("errors.app_not_found", &[("name", input.text.trim())]))
        }
    }
}

/// The answer to `ask_which_app`: one of the apps it offered, tapped or said.
pub(super) fn which(frame: &mut DialogueFrame, input: &TurnIn) -> Option<String> {
    let offered: Vec<InstalledApp> = frame.which_apps.clone();
    match find(&answer_query(input.text), &offered) {
        Found::One(app) => Some(take(frame, app.clone(), input)),
        _ => miss(frame, "ask_which_app", &[]),
    }
}

/// Adds `app` to the draft and goes on to the schedule question.
fn take(frame: &mut DialogueFrame, app: InstalledApp, input: &TurnIn) -> String {
    let mut draft = draft_of(frame);
    if !draft.apps.iter().any(|a| a.path == app.path) {
        draft.apps.push(app);
    }
    frame.which_apps.clear();
    finish(frame, draft, input, false)
}
