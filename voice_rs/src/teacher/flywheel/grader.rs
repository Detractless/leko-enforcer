//! The grader: between turns it takes the queue one item at a time, asks the CLI with the grader
//! model and effort, and turns a valid reply into an entry. A pending route that the grader agrees
//! with goes live, a rejected entry is replaced, a sentence with no entry gets a priority one. A
//! turn that starts cuts a running call and the item stays in the queue. Every graded item adds
//! exactly one stamped training row.

use std::path::Path;
use std::sync::atomic::Ordering;

use super::flywheel_rows::{write, Graded};
use super::learn::{self, Body, Learned};
use super::queue_file::{queue_path, read_lines};
use crate::playbook::entry::{Route, Status};
use crate::playbook::turn_hit::normalize;
use crate::playbook::teacher_check::teacher_reply_check::check_line;
use crate::teacher::cli_call::{invoke, Outcome, Role};
use crate::teacher::live_state::counter_file::{self, update, Kind};
use crate::teacher::live_state::health::Block;
use crate::teacher::live_state::session::{of, Session};
use crate::teacher::prompt::{build, Payload, ROUTE_LABELS};
use crate::teacher::reply_json::{read, Reply};
use crate::teacher::settings::Settings;

/// What the grader decided for one item; `None` means the reply is not usable and nothing is written.
fn body_for(settings: &Settings, utterance: &str, reply: &Reply) -> Option<Body> {
    match reply {
        Reply::Answer { text, .. } => {
            let extra = &leko_core::spec_lock::compiled().extra_words;
            check_line(text, &[normalize(utterance)], extra).ok().map(|_| Body::Answer(text.clone()))
        }
        Reply::Route { label, sub_label, sentence, confidence } => {
            let sure = *confidence >= settings.confident_route;
            (sure && ROUTE_LABELS.contains(&label.as_str()) && !sentence.trim().is_empty())
                .then(|| Body::Route(Route { label: label.clone(), sub_label: sub_label.clone(), sentence: sentence.clone() }))
        }
        Reply::Abstain => Some(Body::Abstain),
    }
}

/// Grades the queue item at `index`. Returns false when the work must stop here.
fn grade_one(session: &Session, settings: &Settings, cli: &Path, index: usize, row: &serde_json::Value) -> bool {
    let dir = session.dir();
    let utterance = row.get("utterance").and_then(|v| v.as_str()).unwrap_or_default().to_string();
    let finish = || update(dir, |c| c.queue_done = c.queue_done.max(index as u64 + 1));
    if normalize(&utterance).is_empty() {
        finish();
        return true;
    }
    if !counter_file::take(dir, Kind::Grade, settings.daily_grade_cap) {
        return false;
    }
    let payload = Payload { utterance: utterance.clone(), ..Payload::default() };
    let built = build(settings, &payload);
    let cancelled = || session.stop_grader.load(Ordering::SeqCst) || session.turn_active.load(Ordering::SeqCst);
    match invoke(settings, cli, Role::Grade, &built.text, &cancelled) {
        Outcome::Cancelled => false,
        Outcome::Timeout | Outcome::SpawnFail(_) => {
            session.with_health(|h| h.failed(settings, ""));
            false
        }
        Outcome::Done { code, stdout, stderr, file } => {
            let reply = match read(settings, code, &stdout, file.as_deref()) {
                Ok(reply) => reply,
                Err(reason) if code != Some(0) => {
                    session.with_health(|h| h.failed(settings, &format!("{stdout} {stderr} {reason}")));
                    return false;
                }
                Err(_) => {
                    finish();
                    return true;
                }
            };
            session.with_health(|h| h.ok());
            let id = learn::id_for(&utterance);
            if let Some(body) = body_for(settings, &utterance, &reply) {
                let priority = matches!(row.get("kind").and_then(|v| v.as_str()), Some("rated_down" | "regrade"));
                let learned = Learned { utterance: &utterance, body, status: Status::Live, priority };
                if let Err(problem) = learn::put(dir, &learned) {
                    eprintln!("[leko-voice] teacher grader: {problem}");
                }
            }
            let graded = Graded { entry_id: &id, sentence: &utterance, reply: &reply, backend: &settings.backend, model: &settings.grader_model, ts_ms: chrono::Utc::now().timestamp_millis() };
            if let Err(problem) = write(dir, &graded) {
                eprintln!("[leko-voice] teacher grader: {problem}");
            }
            finish();
            true
        }
    }
}

/// Works the queue until it is empty, a turn starts, the cap is reached or a call fails.
pub fn drain(dir: &Path) {
    let session = of(dir);
    session.stop_grader.store(false, Ordering::SeqCst);
    loop {
        if session.turn_active.load(Ordering::SeqCst) || session.stop_grader.load(Ordering::SeqCst) {
            return;
        }
        if session.with_health(|h| h.block()) != Block::None {
            return;
        }
        let Some((settings, cli)) = session.ready() else { return };
        let done = counter_file::snapshot(dir).queue_done;
        let lines = read_lines(&queue_path(dir));
        let Some(next) = lines.into_iter().find(|l| l.index as u64 >= done) else { return };
        let Some(row) = next.row else {
            update(dir, |c| c.queue_done = c.queue_done.max(next.index as u64 + 1));
            continue;
        };
        if !grade_one(&session, &settings, &cli, next.index, &row) {
            return;
        }
    }
}
