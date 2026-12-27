//! One message through a picked model. The model is asked once; when a cloud model only looked things
//! up it is asked one more time with the real results. For a model on this Mac the app's own words
//! for the result are the answer, which is quicker and never changes a number; it is asked again only
//! after a call the app does not do. A change is answered with the app's own words for what happened,
//! never the model's.

use std::path::Path;

use serde_json::{json, Value};

use super::chat_prompt::{build, build_again, build_on_this_mac, Ask};
use super::model_reply::{press_check, read, read_for_open_rule, read_on_this_mac, Call, Said};
use super::talk_memory::plain_length;
use super::{rule_lines, tool_run};
use crate::dialog::actions::apply_rule::ask_missing;
use crate::dialog::actions::turn_steps::TurnIn;
use crate::dialog::model_calls::{draft_merge, waiting_state};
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
    /// True for a model that runs on this Mac.
    pub on_this_mac: bool,
    pub cancelled: &'a dyn Fn() -> bool,
    /// How long each ask of this message waited on the model, in milliseconds, for the turn log.
    pub waits: &'a std::cell::RefCell<Vec<u64>>,
}

/// What came of the message.
#[derive(Debug, PartialEq)]
pub enum Talked {
    /// The reply, the action label for the log, how many asks it took and the tools asked for.
    Answered { speech: String, predicted: &'static str, asks: u32, tools: Vec<&'static str> },
    /// Instant must answer: "timeout" or "failed", and whether the tool said it is signed out.
    Back { why: &'static str, signed_out: bool },
    /// The model pressed a button that is shown: the words a tap on it sends, for the app to run
    /// as it runs a tap, and how many asks it took.
    Pressed { words: String, asks: u32 },
    Cancelled,
}

/// Why one ask gave nothing to carry out.
enum Unusable {
    /// How the message ends.
    End(Talked),
    /// The model answered with something the app does not do: its reply and the reason.
    Refused { text: String, why: String },
}

/// Asks once and reads the reply. With `open_rule` a new rule is being made, so one `add_rule` may
/// hold only parts of it.
fn ask(turn: &Turn, prompt: &str, open_rule: bool) -> Result<(Said, String), Unusable> {
    let failed = |signed_out: bool| Unusable::End(Talked::Back { why: "failed", signed_out });
    let started = std::time::Instant::now();
    let outcome = invoke(turn.settings, turn.cli, Role::Live, prompt, turn.cancelled);
    turn.waits.borrow_mut().push(u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX));
    let (code, stdout, stderr, file) = match outcome {
        Outcome::Cancelled => return Err(Unusable::End(Talked::Cancelled)),
        Outcome::Timeout => return Err(Unusable::End(Talked::Back { why: "timeout", signed_out: false })),
        Outcome::SpawnFail(_) => return Err(failed(false)),
        Outcome::Done { code, stdout, stderr, file } => (code, stdout, stderr, file),
    };
    if (turn.cancelled)() {
        return Err(Unusable::End(Talked::Cancelled));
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
    let got = match (turn.on_this_mac, open_rule) {
        (true, _) => read_on_this_mac(&text, plain_length(turn.input.text).is_some()),
        (false, true) => read_for_open_rule(&text),
        (false, false) => read(&text),
    };
    match got {
        Ok(said) => Ok((said, text)),
        Err(why) => Err(Unusable::Refused { text, why }),
    }
}

/// One ask whose calls fit the real rules. The calls of a model on this Mac are first put right with
/// what the message says, and it may not make a change the user only asks about. With `strict` a call
/// that would change nothing, a rule the user did not name, a rule turned the wrong way, or a new
/// rule without the schedule the user gave is refused as well.
fn checked(turn: &Turn, prompt: &str, talk: &[Value], strict: bool, open_rule: bool) -> Result<Said, Unusable> {
    let (mut said, text) = ask(turn, prompt, open_rule)?;
    let (snap, now, message) = (turn.input.snap(), &turn.input.now, turn.input.text);
    if turn.on_this_mac {
        tool_run::mend(&mut said.calls, message, &snap, now);
    }
    let calls = &said.calls;
    let mut wrong = tool_run::check(calls, &snap, now, open_rule).err().or_else(|| crate::dialog::rule_edit::describe_call::unasked(calls, message));
    if turn.on_this_mac {
        wrong = wrong.or_else(|| tool_run::only_asked(calls, message));
    }
    if strict {
        wrong = wrong
            .or_else(|| tool_run::unnamed_rule(calls, message, talk, &snap))
            .or_else(|| tool_run::turned_wrong(calls, message))
            .or_else(|| tool_run::no_schedule(calls, message))
            .or_else(|| calls.iter().find_map(|call| tool_run::idle(call, &snap, now)));
    }
    match wrong {
        Some(why) => Err(Unusable::Refused { text, why }),
        None => Ok(said),
    }
}

/// The usable reply and how many asks it took. A model on this Mac that sent a call the app does not
/// do hears why and may try once more; small models get most of these right the second time.
fn usable(turn: &Turn, prompt: &str, talk: &[Value], open_rule: bool) -> Result<(Said, u32), Talked> {
    let mut asks = 1;
    let mut got = checked(turn, prompt, talk, turn.on_this_mac, open_rule);
    if let (true, Err(Unusable::Refused { text, why })) = (turn.on_this_mac, &got) {
        if let Some(again) = build_again(prompt, text, why) {
            asks = 2;
            got = checked(turn, &again, talk, false, false);
        }
    }
    match got {
        Ok(said) => Ok((said, asks)),
        Err(Unusable::End(end)) => Err(end),
        Err(Unusable::Refused { why, .. }) => {
            eprintln!("[leko-voice] harness: the reply was refused: {why}");
            Err(Talked::Back { why: "failed", signed_out: false })
        }
    }
}

/// Runs the look-ups and asks once more with what they gave. The app's own lines are the answer
/// when the second ask does not work.
fn look_up(ctx: &mut TurnContext, turn: &Turn, calls: &[Call], first: &Ask) -> Result<String, Talked> {
    let lines: Vec<String> = calls.iter().map(|call| tool_run::run(call, &mut ctx.dialog.frame, turn.input)).collect();
    if turn.on_this_mac {
        return Ok(lines.join(" "));
    }
    let results: Vec<Value> = calls.iter().zip(&lines).map(|(call, line)| json!({"tool": call.tool(), "result": line})).collect();
    let prompt = build(&Ask { results: Some(&results), ..*first });
    match ask(turn, &prompt, false) {
        Err(Unusable::End(Talked::Cancelled)) => Err(Talked::Cancelled),
        Ok((said, _)) if !said.say.is_empty() && said.calls.is_empty() => Ok(said.say),
        _ => Ok(lines.join(" ")),
    }
}

/// After words that were no answer the same question or card waits on: the form's question of a
/// rule being made (`node`) is asked again, any other card is kept as it is.
fn wait_on(ctx: &mut TurnContext, node: Option<&str>) {
    match node {
        Some(node) => draft_merge::still_open(&mut ctx.dialog.frame, node),
        None => waiting_state::keep(&mut ctx.dialog.frame),
    }
}

/// The reply while a question or card waits: parts for the rule being made (`node` is its
/// question), a look-up, or words alone. What waits stays open in each case. Anything else is not
/// carried out, so the app reads the message itself.
fn for_open_rule(ctx: &mut TurnContext, turn: &Turn, said: &Said, asks: u32, node: Option<&str>, first: &Ask) -> Talked {
    let tools: Vec<&'static str> = said.calls.iter().map(Call::tool).collect();
    let (speech, predicted, asks) = match said.calls.as_slice() {
        [] => {
            wait_on(ctx, node);
            (said.say.clone(), "conversation_or_help", asks)
        }
        [call @ Call::AddRule { .. }] if node.is_some() => (draft_merge::merge(&mut ctx.dialog.frame, call, turn.input), "change_state", asks),
        calls if calls.iter().all(|call| call.reads() && !matches!(call, Call::Show(_))) => match look_up(ctx, turn, calls, first) {
            Ok(speech) => {
                wait_on(ctx, node);
                (speech, "inspect_state", 2)
            }
            Err(end) => return end,
        },
        _ => return Talked::Back { why: "failed", signed_out: false },
    };
    Talked::Answered { speech, predicted, asks, tools }
}

/// Sends the message to the picked model and carries out what it asks for.
pub fn talk(ctx: &mut TurnContext, turn: &Turn) -> Talked {
    let now = ctx.clock.instant();
    let talk = ctx.talk.lines(now);
    let snap = turn.input.snap();
    let rules = rule_lines::lines(&snap, &turn.input.now);
    // A cloud model is told the names of the installed apps, and the rule being made when one is.
    let waiting = if turn.on_this_mac { None } else { waiting_state::of(&ctx.dialog.frame) };
    let open = waiting.as_ref().filter(|waiting| waiting.making).map(|waiting| waiting.node.clone());
    let extra = if turn.on_this_mac { Vec::new() } else { draft_merge::beside(&ctx.dialog.frame, &turn.input.apps.apps()) };
    let first = Ask { message: turn.input.text, talk: &talk, rules: &rules, now: &turn.input.now, results: None, extra: &extra };
    let prompt = if turn.on_this_mac { build_on_this_mac(&first) } else { build(&first) };
    let (mut said, asks) = match usable(turn, &prompt, &talk, open.is_some()) {
        Ok(got) => got,
        Err(end) => return end,
    };
    // A card or question an earlier reply of a cloud model made, which the user has not answered.
    let own_card = !turn.on_this_mac && crate::dialog::model_calls::draft_calls::is_answer(&ctx.dialog.frame, turn.input.text).is_some();
    // A press is checked against the buttons that are shown; the app then runs it as it runs a tap.
    match press_check::read(ctx, &said.calls) {
        Some(Ok(words)) => return Talked::Pressed { words, asks },
        Some(Err(speech)) => {
            if waiting.is_some() || own_card {
                wait_on(ctx, open.as_deref());
            }
            return Talked::Answered { speech, predicted: "conversation_or_help", asks, tools: vec!["press"] };
        }
        None => {}
    }
    if let Some(node) = open {
        return for_open_rule(ctx, turn, &said, asks, Some(&node), &first);
    }
    // Words or a look-up while a card of a saved rule, a confirm or the model's own draft waits: it
    // waits on, unsaved. Only a change in the reply takes the place of a draft.
    let words = said.calls.iter().all(|call| call.reads() && !matches!(call, Call::Show(_)));
    if (waiting.is_some() || own_card) && words && crate::dialog::model_calls::show_asked::read(turn.input.text).is_none() {
        return for_open_rule(ctx, turn, &said, asks, None, &first);
    }
    if waiting.is_some() {
        // A change or a card takes its place: a seal or a delete that waited is dropped, never done.
        if ctx.dialog.frame.pending_question.is_some() {
            ctx.dialog.frame.cancel_waiting();
        }
    }
    // The talk moved on: an older rule card is no longer what "it" means, and a draft this model
    // started is either made by this reply or not wanted any more.
    if ctx.dialog.frame.draft.as_ref().is_some_and(|draft| draft.is_applied() || draft.asked_by_model) {
        ctx.dialog.frame.draft = None;
    }
    // A question or an edit card an earlier reply made is dropped: this message was not its answer.
    let frame = &mut ctx.dialog.frame;
    let on_off = matches!(frame.pending_question, Some(crate::dialog::actions::PendingQuestion::TurnRules { .. }));
    if frame.model_asked || on_off || frame.edit.as_ref().is_some_and(|mode| mode.by_model) {
        crate::dialog::model_calls::draft_calls::drop_waiting(frame);
    }
    // Small models make a rule out of a complaint; one with no time from the user is asked about. The
    // question is opened with its buttons, and a sentence that is not one of them comes back here.
    let when = if turn.on_this_mac { tool_run::ask_when(&said.calls, turn.input.text, &talk, &snap) } else { None };
    if let Some(draft) = when {
        let speech = ask_missing(&mut ctx.dialog.frame, &draft);
        ctx.dialog.frame.draft = Some(draft);
        return Talked::Answered { speech, predicted: "conversation_or_help", asks, tools: Vec::new() };
    }
    // A message that plainly asks to see the rules or the usage gets the card when the model sent no tool,
    // and the usage card when all the model did was look up the whole Mac's time in words.
    let asked = crate::dialog::model_calls::show_asked::read(turn.input.text);
    let usage_asked = matches!(asked, Some(crate::dialog::model_calls::shown_card::Shown::Usage(_)));
    if said.calls.is_empty() || (usage_asked && said.calls.iter().all(|call| matches!(call, Call::SeeUsage { name: None, .. }))) {
        said.calls = asked.map(Call::Show).into_iter().collect();
    }
    let tools: Vec<&'static str> = said.calls.iter().map(Call::tool).collect();
    // With no change in the reply, the first show is the answer: the app's card and line, no second ask.
    let show = said.calls.iter().find(|call| matches!(call, Call::Show(_))).filter(|_| said.calls.iter().all(Call::reads));
    let (speech, predicted, asks) = if said.calls.is_empty() {
        let say = if turn.on_this_mac { rule_lines::without_ids(&said.say, &snap) } else { said.say };
        (say, "conversation_or_help", asks)
    } else if let Some(show) = show {
        (tool_run::run(show, &mut ctx.dialog.frame, turn.input), "inspect_state", asks)
    } else if said.calls.iter().all(Call::reads) {
        match look_up(ctx, turn, &said.calls, &first) {
            Ok(speech) => (speech, "inspect_state", if turn.on_this_mac { asks } else { 2 }),
            Err(end) => return end,
        }
    } else {
        // A show beside a change is not run: the change's own card is the one on screen.
        // Every change waits for the user's yes: a draft or a question comes first.
        let changes: Vec<&Call> = said.calls.iter().filter(|call| !call.reads()).collect();
        (crate::dialog::model_calls::draft_calls::run(&changes, &mut ctx.dialog.frame, turn.input), "change_state", asks)
    };
    Talked::Answered { speech, predicted, asks, tools }
}
