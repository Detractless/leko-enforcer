//! A new rule that is being made, as a picked cloud model sees it and adds to it. One `add_rule`
//! with only the parts a message gives is put into the rule so far: a part that was sent replaces
//! that part, a part that was not sent stays. Nothing here saves a rule; only Save Rule does.

use leko_core::models::Penalty;
use serde_json::{json, Value};

use crate::app_catalog::InstalledApp;
use crate::dialog::actions::apply_rule::{ask_missing, draft_targets, opened_targets};
use crate::dialog::actions::turn_steps::TurnIn;
use crate::dialog::actions::DialogueFrame;
use crate::dialog::block_step::{explicit_cancel, is_no, is_yes, plain};
use crate::dialog::rule_draft::{NameChoice, RuleDraft};
use crate::dialog::rule_form::{review_step, shortcut};
use crate::dialog::spec;
use crate::dialog::spec::dialogue_flow::{ask, draft_of, guided_finish, is_guided, is_question};
use crate::harness::model_reply::{Call, When};
use crate::harness::tool_run::{app_named, new_draft};

/// Questions of the guided form a model is never asked at: the name is the user's own words, and
/// the others belong to a rule that is saved already.
const NOT_FOR_A_MODEL: [&str; 4] = ["ask_rule_name", "ask_pass_kind", "ask_term", "rule_applied"];
/// The questions that ask what the rule is for.
const TARGET_QUESTIONS: [&str; 9] =
    ["ask_target_kind", "ask_app_kind", "ask_website_kind", "ask_device_action", "pick_site", "pick_app", "pick_topic", "speak_custom", "ask_which_app"];
/// The fewest words of a message that goes to the model; a shorter one is an answer the app reads.
const FULL_SENTENCE: usize = 4;
/// The most installed app names sent with one message.
const MAX_NAMES: usize = 400;

/// The rule being made, when one is.
fn so_far(frame: &DialogueFrame) -> Option<&RuleDraft> {
    frame.draft.as_ref().filter(|draft| !draft.is_applied())
}

/// The question that waits while a new rule is being made and is not saved, or None. A draft a
/// model made whole waits for the user's yes and is not such a rule.
pub fn open_rule(frame: &DialogueFrame) -> Option<String> {
    let node = frame.open.as_deref().filter(|node| is_guided(node) && !NOT_FOR_A_MODEL.contains(node))?;
    let own = !so_far(frame).is_some_and(|draft| draft.asked_by_model);
    (own && frame.pending_question.is_none() && frame.edit.is_none()).then(|| node.to_string())
}

/// True when `text` goes to the cloud model while that question waits: a full sentence that is not
/// one of the question's buttons and not a plain yes, no, save or cancel.
pub fn hears(frame: &DialogueFrame, text: &str) -> bool {
    let Some(node) = open_rule(frame) else { return false };
    let said = plain(text);
    let button = spec::node(&node).is_some_and(|node| spec::only_an_option(&node, text));
    // On the ready-to-save card "save", "seal" and "pass" are its own buttons, in any sentence
    // that is not a question about them.
    let kept = plain(&shortcut::without_refusals(text).0);
    let saves = node == "review_rule" && !is_question(&said) && kept.split(' ').any(|word| matches!(word, "save" | "seal" | "pass" | "discard"));
    let plain_answer = is_yes(&said) || is_no(&said) || explicit_cancel(text) || saves;
    text.split_whitespace().count() >= FULL_SENTENCE && !button && !plain_answer
}

/// The rule so far in the words of the `add_rule` tool, so the model sees what is still missing.
fn rule_so_far(draft: &RuleDraft) -> Value {
    let clock = |minute: u32| format!("{:02}:{:02}", minute / 60, minute % 60);
    let schedule = match (&draft.routine, draft.minutes) {
        _ if draft.pomodoro => json!("pomodoro"),
        _ if draft.usage.is_some() => json!("a usage limit"),
        (Some((days, window)), _) => json!({"days": days, "start": clock(window.start_minute), "end": clock(window.end_minute)}),
        (None, Some(minutes)) => json!({"minutes": minutes}),
        _ if draft.always_on => json!({"always": true}),
        _ if draft.until.is_some() => json!("until a set time"),
        _ => Value::Null,
    };
    let name = match &draft.name {
        Some(NameChoice::Typed(name)) => json!(name),
        Some(NameChoice::Default) => json!({"default_name": true}),
        None => Value::Null,
    };
    json!({
        "target": if draft.has_target() { json!(draft_targets(draft)) } else { Value::Null },
        "sites": draft.sites,
        "apps": draft.apps.iter().map(|app| app.name.as_str()).collect::<Vec<_>>(),
        "schedule": schedule,
        "name": name,
        "when_opened": draft.penalty.map(|penalty| if penalty == Penalty::ForceMinimize { "minimize" } else { "close" }),
    })
}

/// What a cloud model is told beside the message: the names of the installed apps on every ask,
/// and while a new rule is being made the rule so far and the question that waits with its button
/// names. Names only: no file path and no app id is in here.
pub fn beside(frame: &DialogueFrame, installed: &[InstalledApp]) -> Vec<(&'static str, Value)> {
    let mut names: Vec<&str> = installed.iter().map(|app| app.name.trim()).filter(|name| !name.is_empty()).collect();
    names.sort_unstable();
    names.dedup();
    names.truncate(MAX_NAMES);
    let mut out = vec![("apps", json!(names))];
    if let Some(node) = open_rule(frame) {
        let buttons: Vec<String> = spec::node(&node).map(|node| node.options.into_iter().map(|option| option.label).collect()).unwrap_or_default();
        out.push(("open_rule", rule_so_far(&so_far(frame).cloned().unwrap_or_default())));
        out.push(("question", json!({"id": node, "buttons": buttons})));
    }
    out
}

/// Asks the waiting question again and returns its words.
fn ask_again(frame: &mut DialogueFrame, node: &str) -> String {
    match (node, so_far(frame).cloned()) {
        ("review_rule", Some(draft)) => review_step::open(frame, draft),
        ("ask_penalty", Some(draft)) => ask(frame, node, &[("target", &opened_targets(&draft))]),
        ("ask_schedule", Some(draft)) => ask(frame, node, &[("target", &draft_targets(&draft))]),
        _ => ask(frame, node, &[]),
    }
}

/// After words that were not an answer to the form: the same question still waits with its buttons.
pub fn still_open(frame: &mut DialogueFrame, node: &str) {
    let _ = ask_again(frame, node);
}

/// Puts the parts of one `add_rule` into the rule being made and asks the next open question. An
/// app name that fits no installed app, or more than one, changes nothing: the user is told and
/// the same question waits.
pub fn merge(frame: &mut DialogueFrame, call: &Call, input: &TurnIn) -> String {
    let Call::AddRule { sites, apps, when, name, penalty } = call else { return String::new() };
    let node = frame.open.clone().unwrap_or_default();
    let installed = input.apps.apps();
    let mut found: Vec<InstalledApp> = Vec::new();
    for app in apps {
        match app_named(app, &installed) {
            Some(app) if found.iter().any(|known| known.bundle_id == app.bundle_id) => {}
            Some(app) => found.push(app),
            None => return format!("{} {}", spec::say("errors.app_not_one", &[("name", app)]), ask_again(frame, &node)),
        }
    }
    let mut draft = draft_of(frame);
    if !sites.is_empty() {
        draft.sites = sites.clone();
    }
    if !found.is_empty() {
        draft.apps = found;
    }
    if !matches!(when, When::Part { .. }) {
        // A new schedule replaces the one before it, whatever kind that was.
        let timed = new_draft(&[], &[], when, input);
        (draft.minutes, draft.until, draft.always_on, draft.routine) = (timed.minutes, None, timed.always_on, timed.routine);
        (draft.pomodoro, draft.pomodoro_cycle, draft.usage, draft.sharing_asked) = (false, None, None, false);
    }
    if name.is_some() {
        draft.name = name.clone();
    }
    if penalty.is_some() && !draft.apps.is_empty() {
        draft.penalty = *penalty;
    }
    frame.misses = 0;
    if draft.is_complete() {
        frame.open = None;
        return guided_finish::next(frame, draft, input);
    }
    // Still no schedule: a question below the schedule question waits on, any other leads to it.
    let below = draft.has_target() && !TARGET_QUESTIONS.contains(&node.as_str());
    frame.draft = Some(draft.clone());
    if below {
        ask_again(frame, &node)
    } else {
        ask_missing(frame, &draft)
    }
}
