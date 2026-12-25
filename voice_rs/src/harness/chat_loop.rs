//! One message through a picked cloud model. The model is asked once; when it only looked things up
//! it is asked one more time with the real results. A change is answered with the app's own words
//! for what happened, never the model's. A message never causes more than two asks.

use std::path::Path;

use serde_json::{json, Value};

use super::chat_prompt::{build, Ask};
use super::model_reply::{read, Call, Said};
use super::{rule_lines, tool_run};
use crate::dialog::actions::turn_steps::TurnIn;
use crate::model_choice::model_actions::says_signed_out;
use crate::teacher::cli_call::{invoke, Outcome, Role};
use crate::teacher::reply_json::model_text;
use crate::teacher::settings::Settings;
use crate::turn_context::TurnContext;

/// The picked model's tool and the message for it.
pub struct Turn<'a> {
    pub input: &'a TurnIn<'a>,
    pub settings: &'a Settings,
    pub cli: &'a Path,
    pub cancelled: &'a dyn Fn() -> bool,
}

/// What came of the message.
#[derive(Debug, PartialEq)]
pub enum Talked {
    /// The reply, the action label for the log, how many asks it took and the tools asked for.
    Answered { speech: String, predicted: &'static str, asks: u32, tools: Vec<&'static str> },
    /// Instant must answer: "timeout" or "failed", and whether the tool said it is signed out.
    Back { why: &'static str, signed_out: bool },
    Cancelled,
}

/// Asks once and reads the reply; the error is how the message ends when it cannot be used.
fn ask(turn: &Turn, prompt: &str) -> Result<Said, Talked> {
    let failed = |signed_out: bool| Talked::Back { why: "failed", signed_out };
    let (code, stdout, stderr, file) = match invoke(turn.settings, turn.cli, Role::Live, prompt, turn.cancelled) {
        Outcome::Cancelled => return Err(Talked::Cancelled),
        Outcome::Timeout => return Err(Talked::Back { why: "timeout", signed_out: false }),
        Outcome::SpawnFail(_) => return Err(failed(false)),
        Outcome::Done { code, stdout, stderr, file } => (code, stdout, stderr, file),
    };
    if (turn.cancelled)() {
        return Err(Talked::Cancelled);
    }
    let signed_out = || [&stdout, &stderr, file.as_deref().unwrap_or("")].iter().any(|text| says_signed_out(text));
    let text = match (code, model_text(turn.settings, &stdout, file.as_deref())) {
        (Some(0), Ok(text)) => text,
        _ => return Err(failed(signed_out())),
    };
    // A sign-in notice can come as a plain sentence with no error code; it is not an answer.
    if !text.contains('{') && says_signed_out(&text) {
        return Err(failed(true));
    }
    read(&text).map_err(|why| {
        eprintln!("[leko-voice] harness: the reply was refused: {why}");
        failed(false)
    })
}

/// Runs the look-ups and asks once more with what they gave. The app's own lines are the answer
/// when the second ask does not work.
fn look_up(ctx: &mut TurnContext, turn: &Turn, calls: &[Call], talk: &[Value], rules: &[Value]) -> Result<String, Talked> {
    let lines: Vec<String> = calls.iter().map(|call| tool_run::run(call, &mut ctx.dialog.frame, turn.input)).collect();
    let results: Vec<Value> = calls.iter().zip(&lines).map(|(call, line)| json!({"tool": call.tool(), "result": line})).collect();
    let prompt = build(&Ask { message: turn.input.text, talk, rules, now: &turn.input.now, results: Some(&results) });
    match ask(turn, &prompt) {
        Err(Talked::Cancelled) => Err(Talked::Cancelled),
        Ok(said) if !said.say.is_empty() && said.calls.is_empty() => Ok(said.say),
        _ => Ok(lines.join(" ")),
    }
}

/// Sends the message to the picked model and carries out what it asks for.
pub fn talk(ctx: &mut TurnContext, turn: &Turn) -> Talked {
    let now = ctx.clock.instant();
    let talk = ctx.talk.lines(now);
    let snap = turn.input.snap();
    let rules = rule_lines::lines(&snap, &turn.input.now);
    let prompt = build(&Ask { message: turn.input.text, talk: &talk, rules: &rules, now: &turn.input.now, results: None });
    let said = match ask(turn, &prompt) {
        Ok(said) => said,
        Err(end) => return end,
    };
    if let Err(why) = tool_run::check(&said.calls, &turn.input.snap()) {
        eprintln!("[leko-voice] harness: the calls were refused: {why}");
        return Talked::Back { why: "failed", signed_out: false };
    }
    // The talk moved on: an older rule card is no longer what "it" means.
    if ctx.dialog.frame.draft.as_ref().is_some_and(|draft| draft.is_applied()) {
        ctx.dialog.frame.draft = None;
    }
    let tools: Vec<&'static str> = said.calls.iter().map(Call::tool).collect();
    let (speech, predicted, asks) = if said.calls.is_empty() {
        (said.say, "conversation_or_help", 1)
    } else if said.calls.iter().all(Call::reads) {
        match look_up(ctx, turn, &said.calls, &talk, &rules) {
            Ok(speech) => (speech, "inspect_state", 2),
            Err(end) => return end,
        }
    } else {
        let lines: Vec<String> = said.calls.iter().map(|call| tool_run::run(call, &mut ctx.dialog.frame, turn.input)).collect();
        (lines.join(" "), "change_state", 1)
    };
    Talked::Answered { speech, predicted, asks, tools }
}
