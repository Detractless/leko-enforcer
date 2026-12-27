//! Who answers a turn. With Claude, Gemini or Codex picked, a new message goes through the harness:
//! the model talks in its own words and may ask for the app's tools. A cloud model also hears every
//! sentence while a question or card waits; a tap, a button's own words and a plain yes, no or
//! cancel stay the app's. Every message while Instant is picked goes to Instant as before. A slow
//! or failed tool gives the turn to Instant with one short line. No Teacher file is written.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use leko_core::model_catalog::added_list::AddedEntry;
use leko_glide::scoring::Scorer;
use leko_glide::{DecisionError, TurnRouteOutcome};
use serde_json::json;

use super::add_model::{self, added_settings::settings_for};
use super::chosen_model::INSTANT;
use super::model_tools::find_tool;
use super::picked_model::load_id;
use crate::dialog::actions::setup_answers::pick_answer;
use crate::dialog::actions::turn_steps::{self, TurnIn};
use crate::dialog::model_calls::waiting_state;
use crate::dialog::rule_edit::undo_chips::OUTCOME_NODES;
use crate::dialog::spec;
use crate::harness::chat_loop::{talk, Talked, Turn};
use crate::playbook::turn_hit::normalize;
use crate::playbook::turn_log::TurnLog;
use crate::playbook::{self, Hit};
use crate::turn_context::TurnContext;

/// What the picked tool came to for one message.
enum Asked {
    /// Instant is picked, or the message is not for a tool.
    NotUsed,
    /// The harness answered: the action label and the reply.
    Answered(&'static str, String),
    /// The tool did not do its part: the name it is shown by and why ("timeout" or "failed").
    Back(String, &'static str),
    /// The model pressed a shown button: the words a tap on it sends, which the app now runs.
    Pressed(String),
}

/// The step's result: the turn is over (predicted label and speech), or Instant's outcome goes on
/// to the real dispatch.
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
fn lead_line(name: &str, why: &str, by: &str) -> Option<String> {
    match why {
        "timeout" => Some(format!("{name} took too long, so {by} answered.")),
        "failed" => Some(format!("{name} did not answer, so {by} answered.")),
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

/// True for a node that only offers buttons under something finished and waits for no answer.
fn only_offers(node: &str) -> bool {
    node == "usage_card" || OUTCOME_NODES.contains(&node)
}

/// A tool is asked only for a new message: not an empty one, not an answer to a question the app is
/// waiting on, not the words of a button offered under a finished change, and not "undo" while the
/// app holds a step to take back (the models have no tool for that). A model on this Mac also hears
/// what follows the schedule question it led to, unless that is one of the question's buttons.
fn for_a_tool(ctx: &TurnContext, text: &str, on_this_mac: bool) -> bool {
    let frame = &ctx.dialog.frame;
    if frame.undo.is_some() && normalize(text) == "undo" {
        return false;
    }
    if normalize(text).is_empty() {
        return false;
    }
    // A draft or question a model made waits for the user's yes or no, which the app reads itself;
    // any other message goes to the model and the old draft is dropped.
    if let Some(answered) = crate::dialog::model_calls::draft_calls::is_answer(frame, text) {
        return !answered;
    }
    // A cloud model hears every message while a question or card waits. The app reads a message
    // itself only when the whole of it is a tap, a shown button's words or a plain yes, no or cancel.
    if let Some(waiting) = waiting_state::of(frame).filter(|_| !on_this_mac) {
        return !waiting_state::reads_itself(ctx, &waiting, text);
    }
    if frame.pending_question.is_some() || frame.edit.is_some() {
        return false;
    }
    // The user's own words for a description are saved as they are, as Instant does; a model is
    // asked only when the words are still to be written.
    if matches!(crate::dialog::rule_edit::description_edit::read(text, None, &[]), Some(crate::dialog::rule_edit::description_edit::Ask::Set(_) | crate::dialog::rule_edit::description_edit::Ask::Clear)) {
        return false;
    }
    if let Some(draft) = frame.draft.as_ref().filter(|draft| !draft.is_applied()) {
        const ASKED: &str = "ask_schedule";
        let own = on_this_mac && draft.asked_by_model && frame.open.as_deref() == Some(ASKED);
        return own && spec::node(ASKED).is_some_and(|node| !spec::only_an_option(&node, text));
    }
    match frame.open.as_deref() {
        None => true,
        Some(open) if only_offers(open) => spec::node(open).is_none_or(|node| spec::pick_option(&node, text).is_none()),
        Some(_) => false,
    }
}

/// The picked model when it is a tool to ask: its id, the built-in tool or the added entry, and
/// whether it runs on this Mac. None for Instant and for anything that is not a tool.
fn picked_tool(ctx: &TurnContext, text: &str, pill_config: &Path) -> Option<(String, Option<&'static str>, Option<AddedEntry>, bool)> {
    let chosen = load_id(pill_config);
    if chosen == INSTANT {
        return None;
    }
    // One of the three built-in tools, or a model the user added; anything else is not a tool.
    let built_in = super::chosen_model::NAMES.iter().copied().find(|n| *n == chosen);
    let added = built_in.is_none().then(|| add_model::entry(pill_config, &chosen)).flatten();
    let on_this_mac = added.as_ref().is_some_and(|entry| entry.is_local());
    (for_a_tool(ctx, text, on_this_mac) && (built_in.is_some() || added.is_some())).then_some((chosen, built_in, added, on_this_mac))
}

/// True when the picked model would be asked for this message, so no pre-written line may answer first.
pub fn hears(ctx: &TurnContext, text: &str, pill_config: &Path) -> bool {
    picked_tool(ctx, text, pill_config).is_some()
}

fn ask_tool(ctx: &mut TurnContext, before: &TurnIn, pill_config: &Path, cancel: Option<&AtomicBool>, log: &mut TurnLog) -> Result<Asked, DecisionError> {
    let Some((chosen, built_in, added, on_this_mac)) = picked_tool(ctx, before.text, pill_config) else {
        return Ok(Asked::NotUsed);
    };
    let (name, found) = match (built_in, added) {
        (Some(tool), _) => (shown(tool).to_string(), find_tool(tool)),
        (None, Some(entry)) => {
            // A local model's runner is kept while it is picked; start it again if it ended.
            if on_this_mac && super::local_runner::llama_found() {
                super::local_runner::ensure(pill_config, &chosen);
            }
            let found = settings_for(&entry, &add_model::dir_of(pill_config), &add_model::helper());
            (entry.name, found)
        }
        (None, None) => return Ok(Asked::NotUsed),
    };
    let Some((settings, cli)) = found else { return Ok(Asked::Back(name, "failed")) };
    let cancelled = || cancel.is_some_and(|c| c.load(Ordering::Relaxed));
    let waits = std::cell::RefCell::new(Vec::new());
    let talked = talk(ctx, &Turn { input: before, settings: &settings, cli: &cli, on_this_mac, cancelled: &cancelled, waits: &waits });
    // How long each ask waited, so a slow card can be told from a broken one.
    log.extra.push(("ask_ms".to_string(), json!(waits.into_inner())));
    match talked {
        Talked::Cancelled => Err(DecisionError::Runtime("turn cancelled".to_string())),
        Talked::Pressed { words, asks } => {
            log.extra.push(("asks".to_string(), json!(asks)));
            log.extra.push(("tools".to_string(), json!(["press"])));
            Ok(Asked::Pressed(words))
        }
        Talked::Back { why, signed_out } => {
            // A signed out tool goes back to connect; a timeout or any other failure leaves it ready.
            if let (true, Some(tool)) = (signed_out, built_in) {
                super::model_actions::signed_out(pill_config, tool);
            }
            Ok(Asked::Back(name, why))
        }
        Talked::Answered { speech, predicted, asks, tools } => {
            log.base = Some(json!({"engine": chosen, "utterance": before.text, "outcome": predicted, "path": "harness"}));
            log.extra.push(("asks".to_string(), json!(asks)));
            log.extra.push(("tools".to_string(), json!(tools)));
            Ok(Asked::Answered(predicted, speech))
        }
    }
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
    let asked = ask_tool(ctx, before, pill_config, cancel, log)?;
    // A pressed button runs as its own words, through the very steps a tap on it takes.
    let pressed = match &asked {
        Asked::Pressed(words) => Some(words.clone()),
        _ => None,
    };
    let swapped = pressed.as_deref().map(|words| crate::dialog::rule_form::shortcut::with_text(before, words));
    let (before, text) = (swapped.as_ref().unwrap_or(before), pressed.as_deref().unwrap_or(text));
    let (mut lead, mut engine, by_tool) = (None, "glide".to_string(), !matches!(asked, Asked::NotUsed));
    // The on-device model that answers when no tool does: the picked one, Instant, or the first ready.
    let device = super::picked_model::choose_device(pill_config, &super::picked_model::here());
    let by = device.as_ref().map_or("Instant", |d| d.name.as_str()).to_string();
    let (active_text, out) = match asked {
        Asked::Answered(predicted, speech) => return Ok(Decided::Done { predicted: predicted.to_string(), speech: Some(speech) }),
        other => {
            if let Asked::Back(name, why) = other {
                lead = lead_line(&name, why, &by);
                log.extra.push(("model_fallback".to_string(), json!(why)));
            }
            // The worker runs on the folder of the model that decides; Instant uses its own.
            if let Some(d) = &device {
                super::picked_model::set_wanted(d.dir.clone());
                if d.dir.is_some() {
                    engine = d.id.clone();
                }
            }
            // A hello, a thanks or an ok keeps its pre-written line when the model did not answer.
            if lead.is_some() {
                if let Some((predicted, reply)) = spec::spec_wording::phrases::canned(&before.text) {
                    return Ok(Decided::Done { predicted: predicted.to_string(), speech: with_lead(lead.as_deref(), Some(reply)) });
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
                    // "no pass, no seal" refuses them; the router would hear ", no" as words taken back.
                    let (kept, refused) = crate::dialog::rule_form::shortcut::without_refusals(text);
                    if refused && kept.is_empty() {
                        return Ok(Decided::Done { predicted: "change_state".to_string(), speech: with_lead(lead.as_deref(), Some(spec::say("general.refused_extra", &[]))) });
                    }
                    let out = ctx.dialog.route_in(scorer, &kept, None)?;
                    (kept, out)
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
