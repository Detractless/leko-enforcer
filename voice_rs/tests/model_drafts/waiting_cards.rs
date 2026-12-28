//! Test set-up for `model-hears-everything`: a lab brought to each of the eleven questions and cards
//! the app waits on, with a cloud model picked, and what a test reads from it. The names are made up.

use leko_core::models::Seal;
use leko_voice::conversation::footer::line::parse;
use leko_voice::conversation::footer::turn::run_line;
use leko_voice::conversation::footer_of;
use leko_voice::model_choice::add_model::use_helper;
use leko_voice::model_choice::local_runner::use_llama;
use leko_voice::replies::SilentTts;
use serde_json::{json, Value};

use crate::lab::{reply, youtube, ChatLab};

/// The eleven waiting states: a short name, and the name a model is told for it.
pub const STATES: [(&str, &str); 11] = [
    ("kind", "ask_target_kind"),
    ("pick", "pick_app"),
    ("schedule", "ask_schedule"),
    ("when_opened", "ask_penalty"),
    ("name", "ask_rule_name"),
    ("review", "review_rule"),
    ("saved", "rule_applied"),
    ("pass_kind", "ask_pass_kind"),
    ("seal_choice", "seal_choice"),
    ("seal_confirm", "confirm_seal_countdown"),
    ("delete_confirm", "confirm_delete"),
];

/// A question that holds the words "pass" and "seal" and asks for no change.
pub const QUESTION: &str = "Now what is a pass versus a seal?";
/// What the scripted model answers it with.
pub const ANSWER: &str = "A pass is a short break from a rule. A seal locks a rule for a while.";

/// Puts the helper and the runner back when a test ends.
pub struct Helping;
impl Drop for Helping {
    fn drop(&mut self) {
        use_helper(None);
        use_llama(None);
    }
}

/// A reply with words and no tool.
pub fn words() -> Value {
    reply(ANSWER, json!([]))
}

/// A reply that presses one button.
pub fn press(button: &str) -> Value {
    reply("Banana, pressed.", json!([{"tool": "press", "button": button}]))
}

/// One `add_rule` with these parts.
pub fn add(parts: Value) -> Value {
    let mut call = json!({"tool": "add_rule"});
    call.as_object_mut().unwrap().extend(parts.as_object().unwrap().clone());
    reply("Banana, added.", json!([call]))
}

/// The kind question of a new rule, with this model picked and three apps installed.
fn at_kind(model: &str) -> ChatLab {
    let mut chat = ChatLab::with(vec![]);
    chat.lab.thread.install(&[("Sketchpad", "com.example.Sketchpad"), ("Zebra Notes", "com.example.zebra"), ("Zebra Mail", "com.example.zmail")], &[]);
    chat.choose("instant");
    chat.say("Do I have any rules?");
    chat.say("Yes");
    chat.choose(model);
    chat
}

/// The kind question with these parts put in by one scripted reply.
fn filled(parts: Value) -> ChatLab {
    let mut chat = at_kind("claude");
    chat.say_to("use my sketch pad application", add(parts));
    chat
}

/// The ready-to-save card of a rule for Sketchpad, always on, named Deep Focus.
fn at_review() -> ChatLab {
    filled(json!({"apps": ["Sketchpad"], "always": true, "name": "Deep Focus", "when_opened": "close"}))
}

/// A lab where `state` waits, with the cloud model picked. `model` is "claude" for every test of
/// the cloud path; another model is picked at the end, after the same steps.
pub fn at_with(state: &str, model: &str) -> ChatLab {
    let mut chat = match state {
        "kind" => at_kind("claude"),
        "pick" => {
            let mut chat = at_kind("instant");
            chat.say("apps");
            chat.say("specific apps");
            chat
        }
        "schedule" => filled(json!({"apps": ["Sketchpad"]})),
        "when_opened" => filled(json!({"apps": ["Sketchpad"], "always": true, "default_name": true})),
        "name" => filled(json!({"apps": ["Sketchpad"], "always": true, "when_opened": "close"})),
        "review" => at_review(),
        "saved" | "seal_choice" => {
            let mut chat = at_review();
            chat.say("Save Rule");
            if state == "seal_choice" {
                chat.say("Add Seal");
            }
            chat
        }
        "pass_kind" => {
            let mut chat = at_review();
            chat.say("Add Pass");
            chat
        }
        "seal_confirm" => {
            let mut chat = at_review();
            chat.say("Add Seal");
            chat
        }
        "delete_confirm" => {
            let mut rule = youtube(Seal::NoSeal);
            rule.id = "rule-001".to_string();
            let mut chat = ChatLab::with(vec![rule]);
            tap_line(&mut chat, "rules_table", "delete:rule-001").expect("the delete question opens");
            chat
        }
        other => panic!("no such state: {other}"),
    };
    chat.choose(model);
    let told = STATES.iter().find(|(name, _)| *name == state).map(|(_, told)| *told).unwrap();
    let node = if state == "seal_choice" { "rule_applied" } else { told };
    assert_eq!(chat.open_node().as_deref(), Some(node), "{state} waits");
    chat
}

/// A lab where `state` waits, with the cloud model picked.
pub fn at(state: &str) -> ChatLab {
    at_with(state, "claude")
}

/// One tap, as the pill sends it. None when the button is not offered any more.
fn tap_line(chat: &mut ChatLab, node: &str, id: &str) -> Option<String> {
    let line = parse(&json!({"action": "footer_pick", "node": node, "id": id}).to_string())?;
    let lab = &mut chat.lab;
    let config = lab.support.join("pill-config.json");
    let done = run_line(&lab.router, &SilentTts, &mut lab.thread.ctx, &line, &lab.thread.rules, &config, &lab.log, None).unwrap();
    done.map(|result| result.speech.unwrap_or_default())
}

/// The buttons under what waits, as (id, name).
pub fn shown(chat: &ChatLab) -> Vec<(String, String)> {
    let footer = footer_of(&chat.lab.thread.ctx);
    let text = |option: &Value, key: &str| option[key].as_str().unwrap_or_default().to_string();
    footer["options"].as_array().into_iter().flatten().map(|option| (text(option, "id"), text(option, "label"))).collect()
}

/// A tap on the shown button with this name.
pub fn tap(chat: &mut ChatLab, label: &str) -> Option<String> {
    let node = chat.open_node()?;
    let id = shown(chat).into_iter().find(|(_, name)| name == label)?.0;
    tap_line(chat, &node, &id)
}

/// Everything a turn could change: what waits, the rule so far, the saved rules and the buttons.
pub fn snapshot(chat: &ChatLab) -> String {
    let frame = &chat.lab.thread.ctx.dialog.frame;
    let saved = String::from_utf8_lossy(&chat.bytes()).to_string();
    // Every lab has its own folder, so the place of an app on disk is left out.
    let mut draft = format!("{:?}", frame.draft);
    for app in frame.draft.iter().flat_map(|draft| &draft.apps) {
        draft = draft.replace(&format!("{:?}", app.path), "..");
    }
    format!("open {:?}\nwaits {:?}\ndraft {draft}\nbuttons {:?}\nsaved {saved}", frame.open, frame.pending_question, shown(chat))
}

/// Says `text` with `value` as the model's reply; the app's reply and how many asks it took.
pub fn heard(chat: &mut ChatLab, text: &str, value: Value) -> (String, usize) {
    let before = chat.asks();
    let said = chat.say_to(text, value);
    (said, chat.asks() - before)
}
