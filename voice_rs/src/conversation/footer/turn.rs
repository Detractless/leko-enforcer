//! Runs one footer answer as a plain turn. A pick and typed text go through the same text turn
//! as speech; a chosen file goes through the upload turn. Nothing here speaks: the main loop
//! says the reply when the turn is done.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc;
use std::sync::Arc;

use leko_glide::scoring::Scorer;
use leko_glide::DecisionError;

use super::line::{parse, spoken_words, FooterLine};
use super::stale_pick;
use crate::conversation::rule_footer::rule_action;
use crate::conversation::{footer_of, Conversation, TurnTag};
use crate::dialog::candidates::{list_file::file_name, upload_turn};
use crate::dialog::rule_form::card_payloads::app_id;
use crate::dialog::spec::dialogue_flow::text_turn;
use crate::replies::{SilentTts, TurnResult, TurnSignal, VoiceTurnResult};
use crate::turn_context::TurnContext;
use crate::ui_bridge::TurnRunner;
use crate::workers::{GlideWorker, TtsBackend};

/// The words the user's bubble shows for `line`, or None when the answer no longer fits the
/// open question (a stale click).
pub fn bubble_words(ctx: &TurnContext, line: &FooterLine) -> Option<String> {
    match line {
        FooterLine::Pick { node, .. } if rule_action::is_card_node(node) => rule_action::parse(line).map(|action| rule_action::words(&action)),
        FooterLine::Pick { node, id } => spoken_words(&footer_of(ctx), node, id),
        FooterLine::Text { text, .. } => Some(text.clone()),
        FooterLine::File { path, .. } => Some(file_name(path)),
        FooterLine::Targets { node, ids } => targets_names(ctx, node, ids),
    }
}

/// The picked targets by name, every one, with a comma between them, only while that picker is
/// the open question. A listed app shows its name; any other id shows as it was typed.
fn targets_names(ctx: &TurnContext, node: &str, ids: &[String]) -> Option<String> {
    targets_words(ctx, node, ids.len())?;
    let catalog = ctx.apps.apps();
    let name = |id: &String| match catalog.iter().find(|app| node == "pick_app" && &app_id(app) == id) {
        Some(app) => app.name.clone(),
        None => id.trim().to_string(),
    };
    Some(ids.iter().map(name).collect::<Vec<_>>().join(", "))
}

/// True for a raw pill line that only changes the open card in place (a toggle, a staged edit, a
/// usage flip). Such a click leaves the speech running and sends no thinking state.
pub fn quiet_pick(raw: &str) -> bool {
    parse(raw).is_some_and(|line| rule_action::answers_in_place(&line))
}

/// "Use N Apps" or "Use N Websites", only while that picker is the open question. This fixed
/// phrase is what the turn routes, so no app or site name is ever read as a command.
fn targets_words(ctx: &TurnContext, node: &str, n: usize) -> Option<String> {
    if ctx.dialog.frame.open.as_deref() != Some(node) {
        return None;
    }
    let key = match node {
        "pick_app" => "card.use_apps",
        "pick_site" => "card.use_sites",
        _ => return None,
    };
    Some(crate::dialog::spec::say(key, &[("n", &n.to_string())]))
}

/// The turn itself. None when the question is not open any more.
#[allow(clippy::too_many_arguments)]
pub fn run_line(
    scorer: &dyn Scorer,
    tts: &dyn TtsBackend,
    ctx: &mut TurnContext,
    line: &FooterLine,
    rules_path: &Path,
    pill_config_path: &Path,
    decision_log_path: &Path,
    cancel: Option<&AtomicBool>,
) -> Result<Option<VoiceTurnResult>, DecisionError> {
    let node = (line.node() != "_composer").then(|| line.node());
    let text_turn = |text: &str, ctx: &mut TurnContext| {
        text_turn::run(scorer, tts, ctx, node, text, rules_path, pill_config_path, decision_log_path, cancel)
    };
    match line {
        FooterLine::Pick { node, .. } if rule_action::is_card_node(node) => match rule_action::parse(line) {
            Some(action) => Ok(rule_action::run(ctx, &action, rules_path, decision_log_path)),
            None => Ok(None),
        },
        FooterLine::Pick { .. } => match bubble_words(ctx, line) {
            Some(words) => text_turn(&words, ctx),
            None => Ok(None),
        },
        FooterLine::Text { text, .. } => text_turn(text, ctx),
        FooterLine::Targets { node: picker, ids } => match (targets_words(ctx, picker, ids.len()), bubble_words(ctx, line)) {
            (Some(routed), Some(shown)) => {
                ctx.dialog.frame.targets_in = Some(ids.clone());
                let res = text_turn(&routed, ctx)?;
                if res.is_some() {
                    ctx.dialog.history.show_last_user(&shown);
                }
                Ok(res)
            }
            _ => Ok(None),
        },
        FooterLine::File { path, .. } => Ok(upload_turn::run(tts, ctx, line.node(), path, rules_path)),
    }
}

/// Starts the turn for a raw pill line. Returns the new turn's tag, or None when the line is
/// not a footer answer or no longer fits the open question (nothing changes then).
pub fn start(
    runner: &mut TurnRunner,
    conv: &mut Conversation,
    raw: &str,
    paths: [&Path; 3],
    glide: &Arc<GlideWorker>,
) -> Option<TurnTag> {
    let line = parse(raw)?;
    let stale = stale_pick::is_stale(conv.context(), &line);
    // A late pick still runs: it is replayed or answered with the timed out reply.
    let query = if stale { "…".to_string() } else { bubble_words(conv.context(), &line)? };
    // A pick that changes the card in place sends no thinking: a bubble would file the card away
    // and the state change would end the speech animation.
    let quiet = rule_action::answers_in_place(&line);
    let [rules, config, log] = paths.map(PathBuf::from);
    let mut ctx = conv.context().clone();
    let scorer = Arc::clone(glide);
    runner.start_with(glide, move |token, tx: &mpsc::Sender<TurnSignal>, turn_id| {
        if !quiet {
            let _ = tx.send(TurnSignal::Thinking { turn_id, query });
        }
        if stale {
            return match stale_pick::run(scorer.as_ref(), &SilentTts, &mut ctx, &line, &rules, &config, &log, Some(token)) {
                Ok(res) => TurnResult::Completed { speech: res.speech, ctx },
                Err(e) => TurnResult::Error(format!("{e:?}")),
            };
        }
        match run_line(scorer.as_ref(), &SilentTts, &mut ctx, &line, &rules, &config, &log, Some(token)) {
            Ok(Some(res)) => TurnResult::Completed { speech: res.speech, ctx },
            Ok(None) => TurnResult::Ignored,
            Err(e) => TurnResult::Error(format!("{e:?}")),
        }
    });
    Some(conv.begin_turn(runner.last_started_id()))
}
