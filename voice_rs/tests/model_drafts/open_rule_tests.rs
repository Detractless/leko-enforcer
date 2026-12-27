//! The contract `model-fills-open-rule`, part B: while a new rule is being made, a full sentence
//! goes to the picked cloud model with the rule so far, and one reply can fill every part of it.
//! The model is the scripted one of the lab; no real model is asked.

use leko_core::models::Penalty;
use leko_voice::conversation::footer_of;
use leko_voice::dialog::rule_draft::{NameChoice, RuleDraft};
use leko_voice::dialog::spec;
use leko_voice::harness::model_reply::{read, read_on_this_mac};
use leko_voice::model_choice::add_model::{use_helper, Helper};
use leko_voice::model_choice::local_runner::use_llama;
use serde_json::{json, Value};

use crate::lab::{reply, ChatLab, CLAUDE_FAILED};
use crate::scripted_thread::serial;

const SKETCHPAD: &str = "use my sketch pad application";
const ALL_IN_ONE: &str = "use my sketch pad application all the time, name it Deep Focus and close it";

/// A lab with no rules where the target question of a new rule waits, with this model picked.
fn at_target(model: &str) -> ChatLab {
    let mut chat = ChatLab::with(vec![]);
    chat.lab.thread.install(&[("Sketchpad", "com.example.Sketchpad"), ("Zebra Notes", "com.example.zebra"), ("Zebra Mail", "com.example.zmail")], &[]);
    chat.choose("instant");
    chat.say("Do I have any rules?");
    chat.say("Yes");
    assert_eq!(chat.open_node().as_deref(), Some("ask_target_kind"));
    chat.choose(model);
    chat
}

/// The same with Sketchpad picked by the user, so the schedule question waits.
fn at_schedule() -> ChatLab {
    // The app reads the pick itself while Instant is chosen; the cloud model comes in after it.
    let mut chat = at_target("instant");
    let asks = chat.asks();
    chat.say("the sketchpad app");
    assert_eq!((chat.open_node().as_deref(), chat.asks(), apps(&chat)), (Some("ask_schedule"), asks, vec!["Sketchpad".to_string()]));
    chat.choose("claude");
    chat
}

fn add(parts: Value) -> Value {
    let mut call = json!({"tool": "add_rule"});
    call.as_object_mut().unwrap().extend(parts.as_object().unwrap().clone());
    reply("Banana, I did it all.", json!([call]))
}

fn draft(chat: &ChatLab) -> RuleDraft {
    chat.lab.thread.ctx.dialog.frame.draft.clone().unwrap_or_default()
}

fn apps(chat: &ChatLab) -> Vec<String> {
    draft(chat).apps.iter().map(|app| app.name.clone()).collect()
}

fn card(chat: &ChatLab) -> Value {
    chat.lab.thread.ctx.dialog.frame.payload.clone().unwrap_or(Value::Null)
}

/// The ready-to-save card as text, or nothing when another card is shown.
fn review_card(chat: &ChatLab) -> String {
    let form = card(chat)["rule_form"].clone();
    if form["stage"] == "review" { form.to_string() } else { String::new() }
}

/// The button names of a question.
fn buttons(node: &str) -> Vec<String> {
    spec::node(node).map(|node| node.options.into_iter().map(|option| option.label).collect()).unwrap_or_default()
}

/// The buttons shown under the open question.
fn shown_buttons(chat: &ChatLab) -> Vec<String> {
    let footer = footer_of(&chat.lab.thread.ctx);
    footer["options"].as_array().into_iter().flatten().filter_map(|option| option["label"].as_str().map(str::to_string)).collect()
}

/// Says `text` with a reply ready and tells whether the model was asked.
fn asked(chat: &mut ChatLab, text: &str) -> bool {
    let before = chat.asks();
    chat.say_to(text, reply("Words from the model.", json!([])));
    chat.asks() > before
}

/// `model-hears-everything` AC-020: "a full sentence at an open rule goes to the cloud model and short answers do not"
#[test]
fn a_full_sentence_at_an_open_rule_goes_to_the_cloud_model_and_short_answers_do_not() {
    let _lock = serial();
    // Nothing, a plain yes, no or cancel, "undo" and a button's own words are the app's to read.
    for own in ["", "yes", "no", "cancel", "undo", "Apps", "Websites", "Whole Device"] {
        let mut chat = at_target("claude");
        assert!(!asked(&mut chat, own), "{own:?} is read by the app");
    }
    for full in [SKETCHPAD, "please keep me off example.com", "what is a seal exactly?", "the sketchpad app", "save"] {
        let mut chat = at_target("claude");
        assert!(asked(&mut chat, full), "{full:?} goes to the model");
    }
    // At the name question a sentence goes to the model, and its words alone are not the name.
    let mut chat = at_target("claude");
    chat.say_to(SKETCHPAD, add(json!({"apps": ["Sketchpad"], "always": true, "when_opened": "close"})));
    assert_eq!(chat.open_node().as_deref(), Some("ask_rule_name"));
    assert!(asked(&mut chat, "call it my deep focus rule"), "the name question is the model's to hear");
    assert_eq!((chat.open_node().as_deref(), draft(&chat).name), (Some("ask_rule_name"), None));
    chat.say_to("call it my deep focus rule", add(json!({"name": "Deep Focus"})));
    assert_eq!((chat.open_node().as_deref(), draft(&chat).name), (Some("review_rule"), Some(NameChoice::Typed("Deep Focus".to_string()))));
    // On the ready-to-save card a sentence goes to the model and saves nothing; the button's words save.
    assert!(asked(&mut chat, "make it one hour instead"));
    assert!(asked(&mut chat, "okay what happens when I save the rule now") && chat.saved().is_empty(), "a sentence saves nothing");
    assert_eq!(chat.open_node().as_deref(), Some("review_rule"));
    assert!(!asked(&mut chat, "Save Rule") && chat.saved().len() == 1, "Save Rule is the app's own");
    println!("a full sentence at an open rule goes to the cloud model and short answers do not: ok");
}

/// AC-008: "the request holds the rule so far the waiting question and app names only"
#[test]
fn the_request_holds_the_rule_so_far_the_waiting_question_and_app_names_only() {
    let _lock = serial();
    let mut chat = at_target("claude");
    chat.say_to(SKETCHPAD, add(json!({"apps": ["Sketchpad"]})));
    let first = chat.request(1);
    assert_eq!(first["apps"], json!(["Sketchpad", "Zebra Mail", "Zebra Notes"]), "the installed apps, by name");
    assert_eq!(first["open_rule"], json!({"target": null, "sites": [], "apps": [], "schedule": null, "name": null, "when_opened": null}));
    assert_eq!(first["question"], json!({"id": "ask_target_kind", "buttons": buttons("ask_target_kind")}));
    // The next ask holds what the first one put in.
    chat.say_to("every single day all the time, call it Deep Focus", add(json!({"always": true, "name": "Deep Focus"})));
    let second = chat.request(2);
    assert_eq!(second["open_rule"]["apps"], json!(["Sketchpad"]));
    assert_eq!(second["open_rule"]["target"], "the application Sketchpad");
    assert_eq!(second["question"], json!({"id": "ask_schedule", "buttons": ["Time-Based", "Usage-Based"]}));
    chat.say_to("actually what does minimize do here", reply("It hides the window.", json!([])));
    let third = chat.request(3);
    assert_eq!((third["open_rule"]["schedule"].clone(), third["open_rule"]["name"].clone()), (json!({"always": true}), json!("Deep Focus")));
    assert_eq!(third["question"]["id"], "ask_penalty");
    for ask in 1..=3 {
        let prompt = chat.prompt(ask);
        for private in ["com.example", ".app", "rules.json", "/Users/", chat.lab.dir().to_str().unwrap()] {
            assert!(!prompt.contains(private), "ask {ask} holds {private:?}");
        }
    }
    println!("the request holds the rule so far the waiting question and app names only: ok");
}

/// AC-009: "one reply fills target schedule name and the open app choice"
#[test]
fn one_reply_fills_target_schedule_name_and_the_open_app_choice() {
    let _lock = serial();
    let mut chat = at_target("claude");
    let said = chat.say_to(ALL_IN_ONE, add(json!({"apps": ["Sketchpad"], "always": true, "name": "Deep Focus", "when_opened": "close"})));
    let shown = review_card(&chat);
    assert_eq!((chat.open_node().as_deref(), chat.asks()), (Some("review_rule"), 1), "{said}");
    for part in ["Sketchpad", "Always On", "Deep Focus", "Force Close"] {
        assert!(shown.contains(part), "the card lacks {part}: {shown}");
    }
    assert!(!said.contains("Banana"), "the app's own words: {said}");
    // The default name and minimize, with a site beside the app.
    let mut chat = at_target("claude");
    let parts = json!({"sites": ["example.com"], "apps": ["Sketchpad"], "minutes": 60, "default_name": true, "when_opened": "minimize"});
    chat.say_to("keep me off example.com and sketchpad for an hour, default name, minimize it", add(parts));
    let shown = review_card(&chat);
    for part in ["example.com", "Sketchpad", "Rule 001", "Force Minimize"] {
        assert!(shown.contains(part), "the card lacks {part}: {shown}");
    }
    assert_eq!((draft(&chat).minutes, draft(&chat).penalty), (Some(60), Some(Penalty::ForceMinimize)));
    println!("one reply fills target schedule name and the open app choice: ok");
}

/// AC-010: "a field the model did not send keeps the users answer"
#[test]
fn a_field_the_model_did_not_send_keeps_the_users_answer() {
    let _lock = serial();
    let mut chat = at_schedule();
    // Only the name: the app the user picked stays, and the same question waits.
    chat.say_to("please call this one Deep Focus", add(json!({"name": "Deep Focus"})));
    assert_eq!((apps(&chat), draft(&chat).name, chat.open_node().as_deref()), (vec!["Sketchpad".to_string()], Some(NameChoice::Typed("Deep Focus".to_string())), Some("ask_schedule")));
    // A reply as written before this contract, with no name and no open-app choice.
    chat.say_to("make that all the time please", add(json!({"always": true})));
    let now = draft(&chat);
    assert_eq!((apps(&chat), now.always_on, now.name.clone(), now.penalty), (vec!["Sketchpad".to_string()], true, Some(NameChoice::Typed("Deep Focus".to_string())), None));
    assert_eq!(chat.open_node().as_deref(), Some("ask_penalty"));
    // A part that is sent replaces that part only.
    chat.say_to("actually use the zebra notes app", add(json!({"apps": ["Zebra Notes"]})));
    let now = draft(&chat);
    assert_eq!((apps(&chat), now.always_on, now.name), (vec!["Zebra Notes".to_string()], true, Some(NameChoice::Typed("Deep Focus".to_string()))));
    chat.say_to("no make it one hour only", add(json!({"minutes": 60})));
    let now = draft(&chat);
    assert_eq!((apps(&chat), now.always_on, now.minutes), (vec!["Zebra Notes".to_string()], false, Some(60)));
    println!("a field the model did not send keeps the users answer: ok");
}

/// AC-011: "a slow failed or unusable reply falls back to the fixed reader"
#[test]
fn a_slow_failed_or_unusable_reply_falls_back_to_the_fixed_reader() {
    let _lock = serial();
    let mut own = at_target("instant");
    let fixed = own.say(SKETCHPAD);
    let state = |chat: &ChatLab| (chat.open_node(), apps(chat), card(chat));
    assert_eq!(own.open_node().as_deref(), Some("ask_schedule"), "{fixed}");
    // Nothing comes back.
    let mut failed = at_target("claude");
    assert_eq!(failed.say(SKETCHPAD), format!("{CLAUDE_FAILED} {fixed}"));
    assert_eq!(state(&failed), state(&own));
    // A reply that cannot be used: a key that is not agreed, and a change to another rule.
    for bad in [add(json!({"apps": ["Sketchpad"], "colour": "red"})), reply("", json!([{"tool": "delete_rule", "rule": "yt"}])), reply("", json!([{"tool": "show", "what": "rules"}]))] {
        let mut unusable = at_target("claude");
        assert_eq!(unusable.say_to(SKETCHPAD, bad.clone()), format!("{CLAUDE_FAILED} {fixed}"), "{bad}");
        assert_eq!(state(&unusable), state(&own), "{bad}");
    }
    // Past the time limit.
    let mut slow = at_target("claude");
    slow.lab.toml("enabled = false\nlive_timeout_ms = 700");
    slow.slow(1);
    slow.next(&[add(json!({"apps": ["Zebra Notes"]}))]);
    assert_eq!(slow.say(SKETCHPAD), format!("Claude took too long, so Instant answered. {fixed}"));
    assert_eq!(state(&slow), state(&own));
    println!("a slow failed or unusable reply falls back to the fixed reader: ok");
}

/// Puts the helper and the runner back when a test ends.
struct Helping;
impl Drop for Helping {
    fn drop(&mut self) {
        use_helper(None);
        use_llama(None);
    }
}

/// AC-012: "the on device model is asked exactly as before"
#[test]
fn the_on_device_model_is_asked_exactly_as_before() {
    let _lock = serial();
    let mut chat = at_target("claude");
    let list = json!({"version": 1, "models": [{"id": "own-fake", "name": "My model", "kind": "file", "path": "/x/mine.gguf"}]});
    std::fs::write(chat.lab.support.join("added-models.json"), list.to_string()).unwrap();
    use_helper(Some(Helper { exe: chat.lab.fake.clone(), extra: Vec::new() }));
    use_llama(Some(false));
    let _helping = Helping;
    chat.choose("own-fake");
    // A full sentence at the open rule is read by the app.
    assert!(!asked(&mut chat, SKETCHPAD), "no model is asked");
    assert_eq!((chat.open_node().as_deref(), apps(&chat)), (Some("ask_schedule"), vec!["Sketchpad".to_string()]));
    // Its request, once the form is closed, is the messages and the tools and nothing more.
    chat.say("cancel");
    assert!(asked(&mut chat, "the red part of it"), "a new message is its to answer");
    let prompt = chat.prompt(chat.asks());
    let sent: Value = serde_json::from_str(&prompt).expect("one JSON object");
    let keys: Vec<&str> = sent.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(keys, ["messages", "tools"]);
    // Zebra Notes is installed and was never said, so only an app list could hold it.
    for cloud_only in ["Zebra", "open_rule", "\"question\"", "when_opened", "default_name"] {
        assert!(!prompt.contains(cloud_only), "its request holds {cloud_only:?}");
    }
    // The name and the open-app choice are a cloud model's keys only.
    let named = r#"{"tools":[{"tool":"add_rule","sites":["example.com"],"always":true,"name":"Deep Focus"}]}"#;
    assert!(read(named).is_ok() && read_on_this_mac(named, false).is_err());
    println!("the on device model is asked exactly as before: ok");
}

/// AC-013: "nothing is saved before save rule and a repeat adds nothing twice"
#[test]
fn nothing_is_saved_before_save_rule_and_a_repeat_adds_nothing_twice() {
    let _lock = serial();
    let mut chat = at_target("claude");
    let before = chat.bytes();
    let both = json!({"sites": ["example.com"], "apps": ["Sketchpad", "sketchpad"]});
    for _ in 0..2 {
        chat.say_to("use my sketch pad application and example.com", add(both.clone()));
        assert_eq!((apps(&chat), draft(&chat).sites, chat.bytes() == before), (vec!["Sketchpad".to_string()], vec!["example.com".to_string()], true));
        assert_eq!(chat.open_node().as_deref(), Some("ask_schedule"));
    }
    chat.say_to("all the time, default name and close it", add(json!({"always": true, "default_name": true, "when_opened": "close"})));
    assert_eq!((chat.open_node().as_deref(), chat.bytes() == before, chat.saved().len()), (Some("review_rule"), true, 0));
    // Only Save Rule saves, once: the site is one rule and the app is one rule, as always.
    chat.say("Save Rule");
    let targets: Vec<String> = chat.saved().iter().map(|rule| format!("{:?}", rule.target)).collect();
    assert_eq!((targets.len(), chat.asks()), (2, 3), "{targets:?}");
    assert!(targets[0].matches("example.com").count() == 1 && targets[1].matches("com.example.Sketchpad").count() == 1, "{targets:?}");
    println!("nothing is saved before save rule and a repeat adds nothing twice: ok");
}

/// AC-014: "an app name that is not installed is refused and the question stays open"
#[test]
fn an_app_name_that_is_not_installed_is_refused_and_the_question_stays_open() {
    let _lock = serial();
    // No such app, and a name that fits two apps.
    for name in ["Quokka Paint", "Zebra"] {
        let mut chat = at_target("claude");
        let said = chat.say_to("use that one application of mine", add(json!({"apps": [name], "always": true})));
        assert!(said.contains(name) && said.ends_with(&spec::node_say("ask_target_kind", &[])), "{said}");
        assert_eq!((chat.open_node().as_deref(), draft(&chat).has_target(), draft(&chat).always_on), (Some("ask_target_kind"), false, false), "{name}");
        assert_eq!(shown_buttons(&chat), buttons("ask_target_kind"), "the question's buttons are back");
    }
    // In the middle of the form the rule so far stays as it was, schedule and all.
    let mut chat = at_schedule();
    let said = chat.say_to("add quokka paint, all the time", add(json!({"apps": ["Sketchpad", "Quokka Paint"], "always": true})));
    assert!(said.contains("Quokka Paint"), "{said}");
    assert_eq!((chat.open_node().as_deref(), apps(&chat), draft(&chat).always_on), (Some("ask_schedule"), vec!["Sketchpad".to_string()], false));
    assert_eq!(shown_buttons(&chat), ["Time-Based", "Usage-Based"]);
    println!("an app name that is not installed is refused and the question stays open: ok");
}

/// AC-015: "a question in the middle is answered and the rule stays open"
#[test]
fn a_question_in_the_middle_is_answered_and_the_rule_stays_open() {
    let _lock = serial();
    let mut chat = at_schedule();
    let before = (draft(&chat).sites, apps(&chat), draft(&chat).is_complete());
    let said = chat.say_to("what is a seal exactly?", reply("A seal locks a rule for a while.", json!([])));
    assert_eq!(said, "A seal locks a rule for a while.");
    assert_eq!((chat.open_node().as_deref(), (draft(&chat).sites, apps(&chat), draft(&chat).is_complete())), (Some("ask_schedule"), before.clone()));
    assert_eq!(shown_buttons(&chat), ["Time-Based", "Usage-Based"], "the question's buttons are still shown");
    // The same when the model looks the word up first.
    chat.next(&[reply("", json!([{"tool": "explain_word", "word": "pass"}])), reply("A pass is a short break.", json!([]))]);
    assert_eq!(chat.say("and what is a pass then"), "A pass is a short break.");
    assert_eq!((chat.open_node().as_deref(), (draft(&chat).sites, apps(&chat), draft(&chat).is_complete())), (Some("ask_schedule"), before));
    // The form goes on from where it was.
    chat.say("Time-Based");
    assert_ne!(chat.open_node().as_deref(), Some("ask_schedule"));
    assert_eq!((apps(&chat), chat.asks()), (vec!["Sketchpad".to_string()], 3));
    println!("a question in the middle is answered and the rule stays open: ok");
}

/// AC-016: "the session with a cloud model fills every field it hears"
#[test]
fn the_session_with_a_cloud_model_fills_every_field_it_hears() {
    let _lock = serial();
    let mut chat = at_target("claude");
    let before = chat.bytes();
    let first = chat.say_to(SKETCHPAD, add(json!({"apps": ["Sketchpad"]})));
    assert_eq!(first, spec::node_say("ask_schedule", &[("target", "the application Sketchpad")]));
    let second = chat.say_to("all the time, no pass, no seal, name it something default", add(json!({"always": true, "default_name": true})));
    let frame = &chat.lab.thread.ctx.dialog.frame;
    assert_eq!((chat.open_node().as_deref(), frame.pending_question.is_some(), chat.asks()), (Some("ask_penalty"), false, 2), "{second}");
    assert!(!second.to_lowercase().contains("which rule") && review_card(&chat).is_empty(), "{second}");
    chat.say("force close");
    let shown = review_card(&chat);
    for part in ["Sketchpad", "Always On", "Rule 001"] {
        assert!(shown.contains(part), "the card lacks {part}: {shown}");
    }
    // One sentence with everything reaches the same card in one message.
    let mut chat = at_target("claude");
    chat.say_to(ALL_IN_ONE, add(json!({"apps": ["Sketchpad"], "always": true, "name": "Deep Focus", "when_opened": "close"})));
    let shown = review_card(&chat);
    assert_eq!((chat.open_node().as_deref(), chat.asks(), chat.bytes() == before), (Some("review_rule"), 1, true));
    for part in ["Sketchpad", "Always On", "Deep Focus"] {
        assert!(shown.contains(part), "the card lacks {part}: {shown}");
    }
    println!("the session with a cloud model fills every field it hears: ok");
}
