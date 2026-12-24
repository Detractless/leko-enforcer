//! Who decides a turn. With Claude, Gemini or Codex picked, the tool is asked first for every new
//! message and may only pick one of the Teacher's 6 action labels, with a sentence for the real
//! handler. Anything else, and every message while Instant is picked or a question is open, goes
//! to Instant as before. A slow or failed tool gives the turn to Instant with one short line.
//! The tool call, the prompt and the reply reader are the Teacher's; no Teacher file is written.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use leko_glide::scoring::Scorer;
use leko_glide::{DecisionError, TurnRouteOutcome};
use serde_json::json;

use super::chosen_model::{load, INSTANT};
use super::model_tools::find_tool;
use crate::dialog::actions::setup_answers::pick_answer;
use crate::dialog::actions::turn_steps::{self, TurnIn};
use crate::playbook::entry::Route;
use crate::playbook::turn_hit::normalize;
use crate::playbook::turn_log::TurnLog;
use crate::playbook::{self, Hit};
use crate::teacher::cli_call::{invoke, Outcome, Role};
use crate::teacher::prompt::{build, payload_for, ROUTE_LABELS};
use crate::teacher::reply_json::{read, Reply};
use crate::turn_context::TurnContext;

/// What the picked tool came to for one message.
enum Asked {
    /// Instant is picked, or the message is not for a tool.
    NotUsed,
    Route(Route, &'static str),
    Back(&'static str, &'static str),
}

/// The step's result: the turn is over (predicted label and speech), or Instant's or the tool's
/// outcome goes on to the real dispatch.
pub enum Decided {
    Done { predicted: String, speech: Option<String> },
    Go {
        text: String,
        out: TurnRouteOutcome,
        /// The line that starts the reply after a slow or failed tool.
        lead: Option<String>,
        /// True when a tool was in play; the Teacher is not asked then.
        by_tool: bool,
    },
}

fn shown(tool: &str) -> &'static str {
    match tool {
        "claude" => "Claude",
        "gemini" => "Gemini",
        _ => "Codex",
    }
}

/// The one line that starts the reply when the tool did not do its part; `by` is the model that answered.
fn lead_line(tool: &str, why: &str, by: &str) -> Option<String> {
    match why {
        "timeout" => Some(format!("{} took too long, so {by} answered.", shown(tool))),
        "failed" => Some(format!("{} did not answer, so {by} answered.", shown(tool))),
        _ => None,
    }
}

/// `speech` with the line in front of it.
pub fn with_lead(lead: Option<&str>, speech: Option<String>) -> Option<String> {
    match (lead, speech) {
        (Some(line), Some(text)) => Some(format!("{line} {text}")),
        (Some(line), None) => Some(line.to_string()),
        (None, speech) => speech,
    }
}

/// A tool is asked only for a new message: not an empty one and not an answer to a question.
fn for_a_tool(ctx: &TurnContext, text: &str) -> bool {
    !normalize(text).is_empty() && !ctx.dialog.frame.is_open() && ctx.dialog.frame.open.is_none()
}

fn ask_tool(ctx: &TurnContext, text: &str, pill_config: &Path, rules_path: &Path, cancel: Option<&AtomicBool>) -> Result<Asked, DecisionError> {
    let chosen = load(pill_config);
    if chosen == INSTANT || !for_a_tool(ctx, text) {
        return Ok(Asked::NotUsed);
    }
    let tool: &'static str = super::chosen_model::NAMES.iter().copied().find(|n| *n == chosen).unwrap_or(INSTANT);
    let Some((settings, cli)) = find_tool(tool) else { return Ok(Asked::Back(tool, "failed")) };
    let built = build(&settings, &payload_for(ctx, text, rules_path));
    let cancelled = || cancel.is_some_and(|c| c.load(Ordering::Relaxed));
    let stop = || DecisionError::Runtime("turn cancelled".to_string());
    let (code, stdout, stderr, file) = match invoke(&settings, &cli, Role::Live, &built.text, &cancelled) {
        Outcome::Cancelled => return Err(stop()),
        Outcome::Timeout => return Ok(Asked::Back(tool, "timeout")),
        Outcome::SpawnFail(_) => return Ok(Asked::Back(tool, "failed")),
        Outcome::Done { code, stdout, stderr, file } => (code, stdout, stderr, file),
    };
    if cancelled() {
        return Err(stop());
    }
    Ok(match read(&settings, code, &stdout, file.as_deref()) {
        Err(_) => {
            // A signed out tool goes back to connect; a timeout or any other failure leaves it ready.
            if [&stdout, &stderr, file.as_deref().unwrap_or("")].iter().any(|t| super::model_actions::says_signed_out(t)) {
                super::model_actions::signed_out(pill_config, tool);
            }
            Asked::Back(tool, "failed")
        }
        Ok(Reply::Route { label, sub_label, sentence, confidence }) if ROUTE_LABELS.contains(&label.as_str()) && !normalize(&sentence).is_empty() && confidence >= settings.confident_route => {
            Asked::Route(Route { label, sub_label, sentence }, tool)
        }
        Ok(_) => Asked::Back(tool, "no_pick"),
    })
}

/// Decides who answers: the picked tool, or Instant (a learned reply, then the router).
#[allow(clippy::too_many_arguments)]
pub fn decide(
    scorer: &dyn Scorer,
    ctx: &mut TurnContext,
    text: &str,
    before: &TurnIn,
    rules_path: &Path,
    pill_config: &Path,
    decision_log: &Path,
    cancel: Option<&AtomicBool>,
    log: &mut TurnLog,
) -> Result<Decided, DecisionError> {
    let cancelled = || cancel.is_some_and(|c| c.load(Ordering::Relaxed));
    let asked = ask_tool(ctx, text, pill_config, rules_path, cancel)?;
    let (mut lead, mut engine, by_tool) = (None, "glide".to_string(), !matches!(asked, Asked::NotUsed));
    // The on-device model that answers when no tool does: the picked one, Instant, or the first ready.
    let device = super::picked_model::choose_device(pill_config, &super::picked_model::here());
    let by = device.as_ref().map_or("Instant", |d| d.name.as_str()).to_string();
    let (active_text, out) = match asked {
        Asked::Route(route, tool) => {
            engine = tool.to_string();
            (route.sentence.clone(), playbook::route_outcome(&route))
        }
        other => {
            if let Asked::Back(tool, why) = other {
                lead = lead_line(tool, why, &by);
                log.extra.push(("model_fallback".to_string(), json!(why)));
            }
            // The worker runs on the folder of the model that decides; Instant uses its own.
            if let Some(d) = &device {
                super::picked_model::set_wanted(d.dir.clone());
                if d.dir.is_some() {
                    engine = d.id.clone();
                }
            }
            let front = turn_steps::before_route(&mut ctx.dialog.frame, before).or_else(|| pick_answer(&mut ctx.dialog.frame, before));
            if let Some(reply) = front {
                return Ok(Decided::Done { predicted: "change_state".to_string(), speech: with_lead(lead.as_deref(), Some(reply)) });
            }
            if let Some(reply) = crate::dialog::usage_answers::answer(&mut ctx.dialog.frame, text, rules_path, &before.now) {
                return Ok(Decided::Done { predicted: "inspect_state".to_string(), speech: with_lead(lead.as_deref(), Some(reply)) });
            }
            // A learned sentence is answered here, or hands the router's own output to the dispatch.
            let hit = playbook::answer(ctx, text, rules_path, decision_log);
            if let Some(Hit::Reply { id, text: reply }) = hit {
                log.playbook_id = id;
                let speech = with_lead(lead.as_deref(), Some(reply));
                return Ok(Decided::Done { predicted: "inspect_state".to_string(), speech });
            }
            let (mut active, mut out) = match hit {
                Some(Hit::Route { id, route }) => {
                    log.playbook_id = id;
                    (route.sentence.clone(), playbook::route_outcome(&route))
                }
                _ => {
                    // The router is the on-device model: with none ready the user is told where to get one.
                    if device.is_none() {
                        return Ok(Decided::Done { predicted: "inspect_state".to_string(), speech: Some(super::model_list::NEEDS_MODEL.to_string()) });
                    }
                    (text.to_string(), ctx.dialog.route_in(scorer, text, None)?)
                }
            };
            if let Some(again) = ctx.dialog.route_again(scorer, &out, &active, before)? {
                (active, out) = again;
            }
            (active, out)
        }
    };
    if cancelled() {
        return Err(DecisionError::Runtime("turn cancelled".to_string()));
    }
    log.base = Some(json!({
        "engine": engine,
        "utterance": active_text,
        "outcome": out.predicted,
        "path": out.path,
        "sub_label": out.sub_label,
        "stage0": out.stage0,
        "weak_moment_abort": out.weak_moment_abort,
    }));
    if out.weak_moment_abort {
        return Ok(Decided::Done { predicted: out.predicted, speech: lead });
    }
    Ok(Decided::Go { text: active_text, out, lead, by_tool })
}
