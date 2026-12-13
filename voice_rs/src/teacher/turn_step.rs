//! The one step the live turn takes when the local path has given up: ask the Teacher. It runs
//! only for an unsupported or unclear sentence with no question open, only when the Teacher is on
//! and has calls left today, and a cancel kills the call and saves nothing. Whatever comes back is
//! checked: an answer by the reply checker, a route by its label and its confidence. A confident
//! route replaces the router's output so the real dispatch runs it; an unsure one is saved pending.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use leko_glide::{DecisionError, TurnRouteOutcome};
use serde_json::json;

use super::cli_call::{invoke, Outcome, Role};
use super::flywheel::enqueue;
use super::flywheel::learn::{self, Body, Learned};
use super::live_state::counter_file::{take, Kind};
use super::live_state::health::Block;
use super::live_state::session::of;
use super::prompt::{build, payload_for, ROUTE_LABELS};
use super::reply_json::{read, Reply};
use crate::app_catalog::name_match::in_sentence;
use crate::dialog::spec::spec_wording::boundary::unsupported_key;
use crate::playbook::entry::{Route, Status};
use crate::playbook::file_store::{playbook_path, served, support_dir};
use crate::playbook::live_values::{fill, LiveCtx};
use crate::playbook::teacher_check::check_line;
use crate::playbook::turn_hit::normalize;
use crate::playbook::turn_log::TurnLog;
use crate::turn_context::TurnContext;

/// What the step leaves for the rest of the turn.
#[derive(Default)]
pub struct Teach {
    speech: Option<String>,
    trial: Option<Trial>,
}

struct Trial {
    dir: PathBuf,
    utterance: String,
    route: Route,
    rules_before: Option<Vec<u8>>,
}

impl Teach {
    /// The Teacher's own answer, ready to speak.
    pub fn spoken(&self) -> Option<String> {
        self.speech.clone()
    }

    /// Called once the real dispatch has run. A route that did its work is saved live; one that
    /// did nothing is queued instead.
    pub fn finish(self, speech: Option<&str>, rules_path: &Path, log: &mut TurnLog) {
        let Some(trial) = self.trial else { return };
        let worked = if trial.route.label == "change_state" { std::fs::read(rules_path).ok() != trial.rules_before } else { speech.is_some() };
        if !worked {
            enqueue(&trial.dir, "failed", "route did nothing", &trial.utterance, log.turn_id, &[]);
            return;
        }
        let learned = Learned { utterance: &trial.utterance, body: Body::Route(trial.route.clone()), status: Status::Live, priority: false };
        match learn::put(&trial.dir, &learned) {
            Ok(id) => log.playbook_id = id,
            Err(problem) => eprintln!("[leko-voice] teacher: {problem}"),
        }
    }
}

fn unknown_subject(ctx: &TurnContext, text: &str) -> bool {
    let plain = crate::dialog::block_step::plain(text);
    crate::dialog::term_help::explain::is_unknown_subject(&plain, &ctx.apps.apps())
}

/// True for the outcomes where the local path gave up, with nothing waiting for an answer.
fn gave_up(ctx: &TurnContext, text: &str, out: &TurnRouteOutcome, log: &TurnLog) -> bool {
    let frame = &ctx.dialog.frame;
    if normalize(text).is_empty() || frame.is_open() || frame.open.is_some() || !log.playbook_id.is_empty() || out.weak_moment_abort {
        return false;
    }
    match out.predicted.as_str() {
        "unsupported_feature_request" => unsupported_key(text) == "general.unsupported",
        "gibberish_or_aborted" => out.path != "standalone_cancel_immediate_exit",
        // "What is flux?": no term and no installed app, so the Teacher is asked, not the menu.
        "explain_term" => unknown_subject(ctx, text),
        "conversation_or_help" => out.sub_label == "explain_term" && unknown_subject(ctx, text),
        _ => false,
    }
}

/// Asks the Teacher when it applies. An error is only a cancel.
#[allow(clippy::too_many_arguments)]
pub fn ask(
    ctx: &TurnContext,
    text: &str,
    active: &mut String,
    out: &mut TurnRouteOutcome,
    log: &mut TurnLog,
    rules_path: &Path,
    decision_log: &Path,
    cancel: Option<&AtomicBool>,
) -> Result<Teach, DecisionError> {
    let nothing = Ok(Teach::default());
    let Some(dir) = support_dir(decision_log) else { return nothing };
    if !gave_up(ctx, text, out, log) || learn::is_marked_abstain(&served(&playbook_path(&dir)), text) {
        return nothing;
    }
    let session = of(&dir);
    let Some((settings, cli)) = session.ready() else { return nothing };
    let queue = |reason: &str| enqueue(&dir, "failed", reason, text, log.turn_id, &[]);
    match session.with_health(|h| h.block()) {
        Block::LoggedOut => return nothing,
        Block::Paused => {
            queue("paused");
            return nothing;
        }
        Block::None => {}
    }
    if !take(&dir, Kind::Live, settings.daily_live_cap) {
        queue("daily cap");
        return nothing;
    }
    let built = build(&settings, &payload_for(ctx, text, rules_path));
    log.extra.push(("prompt_hash".to_string(), json!(built.hash)));
    let cancelled = || cancel.is_some_and(|c| c.load(Ordering::Relaxed));
    let cancel_error = || DecisionError::Runtime("turn cancelled".to_string());
    let (code, stdout, stderr, file) = match invoke(&settings, &cli, Role::Live, &built.text, &cancelled) {
        Outcome::Cancelled => return Err(cancel_error()),
        Outcome::Timeout => {
            session.with_health(|h| h.failed(&settings, ""));
            queue("timeout");
            return nothing;
        }
        Outcome::SpawnFail(why) => {
            session.with_health(|h| h.failed(&settings, ""));
            queue(&format!("could not start: {why}"));
            return nothing;
        }
        Outcome::Done { code, stdout, stderr, file } => (code, stdout, stderr, file),
    };
    if cancelled() {
        return Err(cancel_error());
    }
    let reply = match read(&settings, code, &stdout, file.as_deref()) {
        Ok(reply) => reply,
        Err(reason) => {
            session.with_health(|h| h.failed(&settings, &format!("{stdout} {stderr}")));
            queue(&reason);
            return nothing;
        }
    };
    session.with_health(|h| h.ok());
    match reply {
        Reply::Answer { text: answer, .. } => {
            let extra = &leko_core::spec_lock::compiled().extra_words;
            if let Err(reject) = check_line(&answer, &[normalize(text)], extra) {
                queue(&format!("refused: {reject:?}"));
                return nothing;
            }
            let now = ctx.clock.proof_now();
            let live = LiveCtx { now: &now, rules_path, apps: &ctx.apps };
            let Some(spoken) = fill(&answer, &live) else {
                queue("refused: live value missing");
                return nothing;
            };
            if !in_sentence(&spoken, &ctx.apps.apps()).is_empty() && in_sentence(text, &ctx.apps.apps()).is_empty() {
                queue("refused: names an app");
                return nothing;
            }
            let learned = Learned { utterance: text, body: Body::Answer(answer), status: Status::Live, priority: false };
            match learn::put(&dir, &learned) {
                Ok(id) => log.playbook_id = id,
                Err(problem) => eprintln!("[leko-voice] teacher: {problem}"),
            }
            Ok(Teach { speech: Some(spoken), trial: None })
        }
        Reply::Skip { .. } => nothing,
        Reply::Abstain => {
            let learned = Learned { utterance: text, body: Body::Abstain, status: Status::Live, priority: false };
            if let Err(problem) = learn::put(&dir, &learned) {
                eprintln!("[leko-voice] teacher: {problem}");
            }
            nothing
        }
        Reply::Route { label, sub_label, sentence, confidence } => {
            if !ROUTE_LABELS.contains(&label.as_str()) || normalize(&sentence).is_empty() {
                queue("refused: label or sentence");
                return nothing;
            }
            let route = Route { label, sub_label, sentence };
            if confidence >= settings.confident_route {
                *active = route.sentence.clone();
                *out = crate::playbook::route_outcome(&route);
                let rules_before = std::fs::read(rules_path).ok();
                return Ok(Teach { speech: None, trial: Some(Trial { dir, utterance: text.to_string(), route, rules_before }) });
            }
            let learned = Learned { utterance: text, body: Body::Route(route), status: Status::Pending, priority: false };
            match learn::put(&dir, &learned) {
                Ok(id) => enqueue(&dir, "pending_route", "unsure route", text, log.turn_id, &[("entry_id", json!(id))]),
                Err(problem) => queue(&format!("refused: {problem}")),
            }
            nothing
        }
    }
}
