//! The eight checks of the contract `model-show-cards`. Each runs for a cloud model and for a model
//! on this Mac, with a fake model that gives a scripted reply to every ask.

use std::collections::BTreeSet;

use leko_core::models::Seal;
use leko_core::TechnologyManagementRule;
use leko_voice::dialog::spec;
use leko_voice::model_choice::add_model::{use_helper, Helper};
use leko_voice::model_choice::local_runner::use_llama;
use serde_json::{json, Value};

use crate::lab::{reply, youtube, ChatLab};
use crate::scripted_thread::{serial, site_rule};

/// The long answer a model gives instead of a card: it must never reach the user.
const LONG: &str = "You have two rules. Block YouTube is on all day. Block Spotify is off. Banana.";

/// Gives the helper and the runner back to the real ones when a test ends.
struct Helping;
impl Drop for Helping {
    fn drop(&mut self) {
        use_helper(None);
        use_llama(None);
    }
}

fn spotify() -> TechnologyManagementRule {
    site_rule("sp", "Block Spotify", &["spotify.com"], false)
}

fn two_rules() -> Vec<TechnologyManagementRule> {
    vec![youtube(Seal::NoSeal), spotify()]
}

/// A lab with these rules and a cloud model picked, or a model on this Mac picked.
fn make(local: bool, rules: Vec<TechnologyManagementRule>) -> (ChatLab, Helping) {
    let chat = ChatLab::with(rules);
    if local {
        let list = json!({"version": 1, "models": [{"id": "own-fake", "name": "My model", "kind": "file", "path": "/x/mine.gguf"}]});
        std::fs::write(chat.lab.support.join("added-models.json"), list.to_string()).unwrap();
        use_helper(Some(Helper { exe: chat.lab.fake.clone(), extra: Vec::new() }));
        use_llama(Some(false));
        chat.choose("own-fake");
    }
    (chat, Helping)
}

fn form(local: bool) -> &'static str {
    if local { "on this Mac" } else { "cloud" }
}

fn show(what: &str) -> Value {
    json!({"tool": "show", "what": what})
}

/// One turn with a scripted reply: what is said and the card in the reply.
fn turn(chat: &mut ChatLab, text: &str, value: Value) -> (String, Option<Value>) {
    chat.next(&[value]);
    ask(chat, text)
}

/// One turn with what is scripted: what is said and the card in the reply.
fn ask(chat: &mut ChatLab, text: &str) -> (String, Option<Value>) {
    chat.lab.thread.ctx.dialog.frame.payload = None;
    let said = chat.say(text);
    (said, chat.lab.thread.ctx.dialog.frame.payload.clone())
}

fn names(rows: &Value) -> Vec<String> {
    rows.as_array().unwrap().iter().map(|row| row["name"].as_str().unwrap().to_string()).collect()
}

/// What Instant says and shows for `text` with these rules, in a lab of its own.
fn instant(text: &str, day: bool) -> (String, Option<Value>) {
    let mut chat = ChatLab::with(two_rules());
    if day {
        chat.day("2026-12-10", &[("com.apple.dt.Xcode", "Xcode", 3600)], &[("youtube.com", 1800)]);
    }
    chat.choose("instant");
    let got = ask(&mut chat, text);
    assert_eq!(chat.asks(), 0, "Instant asks no model");
    got
}

#[test]
fn a_show_call_for_the_rules_opens_the_rules_table_with_the_short_line() {
    let _lock = serial();
    let want = spec::say("status.table_summary", &[("n", "2")]);
    for local in [false, true] {
        let (mut chat, _helping) = make(local, two_rules());
        let (said, card) = turn(&mut chat, "Show me my rules", reply(LONG, json!([show("rules")])));
        assert_eq!(said, want, "{}", form(local));
        assert!(!said.contains("Banana") && !said.contains("Spotify"), "the rules are not read out: {said}");
        let table = card.expect("a card")["rules_table"].clone();
        assert_eq!(names(&table["rows"]), ["Block YouTube", "Block Spotify"], "{}", form(local));
        assert_eq!(chat.asks(), 1, "{}", form(local));
    }
}

#[test]
fn a_show_call_for_one_rule_opens_that_rules_card() {
    let _lock = serial();
    let want = spec::say("status.show_rule", &[("name", "Block Spotify")]);
    for local in [false, true] {
        let (mut chat, _helping) = make(local, two_rules());
        let call = json!({"tool": "show", "what": "rule", "rule": "sp"});
        let (said, card) = turn(&mut chat, "Show me the Spotify rule", reply(LONG, json!([call])));
        assert_eq!(said, want, "{}", form(local));
        let card = card.expect("a card");
        assert!(card.get("rules_table").is_none(), "not the whole table");
        assert_eq!(card["rule_form"]["rule_id"], "sp", "{}", form(local));
        assert_eq!(card["rule_form"]["view"]["id"], "sp", "the pill draws the rule's own card: {}", form(local));
        assert!(said.contains("Block Spotify") && !said.contains("Banana"), "{said}");
    }
}

#[test]
fn a_show_call_for_usage_opens_the_usage_card_of_that_period() {
    let _lock = serial();
    let (want_line, want_card) = instant("Show my usage this week", true);
    let today = instant("Show my usage", true);
    let want_card = want_card.expect("Instant shows the usage card");
    assert!(want_card["usage_card"]["days"].as_array().is_some_and(|days| days.len() > 1), "a week of days");
    for local in [false, true] {
        let (mut chat, _helping) = make(local, two_rules());
        chat.day("2026-12-10", &[("com.apple.dt.Xcode", "Xcode", 3600)], &[("youtube.com", 1800)]);
        let call = json!({"tool": "show", "what": "usage", "period": "this_week"});
        let (said, card) = turn(&mut chat, "Show my usage this week", reply("You used it for 5 hours. Banana.", json!([call])));
        assert_eq!(said, want_line, "{}: the opening line of Instant", form(local));
        assert_eq!(card, Some(want_card.clone()), "{}: the card of Instant", form(local));
        // No period is today, like Instant.
        let (said, card) = turn(&mut chat, "Show my usage", reply("Banana.", json!([show("usage")])));
        assert_eq!((said, card), (today.0.clone(), today.1.clone()), "{}", form(local));
    }
}

#[test]
fn a_show_call_is_one_ask_changes_nothing_and_is_logged() {
    let _lock = serial();
    let calls = [show("rules"), json!({"tool": "show", "what": "rule", "rule": "yt"}), json!({"tool": "show", "what": "usage", "period": "today"})];
    for local in [false, true] {
        let (mut chat, _helping) = make(local, two_rules());
        let folder = chat.lab.thread.rules.parent().unwrap().to_path_buf();
        let listing = || std::fs::read_dir(&folder).unwrap().map(|entry| entry.unwrap().file_name()).collect::<BTreeSet<_>>();
        let (bytes, files) = (chat.bytes(), listing());
        for (i, call) in calls.iter().enumerate() {
            let (said, card) = turn(&mut chat, "Show me what you have", reply("Banana.", json!([call])));
            assert!(!said.is_empty() && !said.contains("Banana") && card.is_some(), "{}: {call}: {said}", form(local));
            assert_eq!(chat.asks(), i + 1, "{}: one ask for each show", form(local));
            let row = chat.last_row();
            assert_eq!((&row["tools"], row["asks"].as_u64()), (&json!(["show"]), Some(1)), "{}: {row}", form(local));
        }
        assert_eq!(chat.bytes(), bytes, "{}: the rules file is the same byte for byte", form(local));
        assert_eq!(listing(), files, "{}: nothing new is saved", form(local));
        assert_eq!(chat.saved().len(), 2);
    }
}

#[test]
fn both_request_forms_offer_show_and_say_when_to_use_it() {
    let _lock = serial();
    let (mut cloud, _helping) = make(false, two_rules());
    cloud.say_to("the red one", reply("Hello.", json!([])));
    let prompt = cloud.prompt(1);
    assert!(prompt.contains(r#"{"tool":"show","what":"rules"}"#), "the cloud form offers show: {prompt}");
    assert!(prompt.contains("asks to see, show or list the rules, one rule or the usage, send the show tool"), "{prompt}");
    assert!(!prompt.contains("without a tool"), "no longer told to answer without a tool");
    let (mut local, _helping) = make(true, two_rules());
    local.say_to("the red one", reply("Hello.", json!([])));
    let sent: Value = serde_json::from_str(&local.prompt(1)).expect("one JSON object");
    let names: Vec<&str> = sent["tools"].as_array().unwrap().iter().map(|tool| tool["function"]["name"].as_str().unwrap()).collect();
    assert_eq!((names.len(), names.contains(&"show")), (14, true), "{names:?}");
    let system = sent["messages"][0]["content"].as_str().unwrap();
    assert!(system.contains("see, show or list the rules, one rule or the usage: then call show."), "{system}");
    assert!(!system.contains("Answer questions about them from there, with no tool."), "the old sentence is gone");
    let show = sent["tools"].as_array().unwrap().iter().find(|tool| tool["function"]["name"] == "show").unwrap();
    assert_eq!(show["function"]["parameters"]["properties"]["what"]["enum"], json!(["rules", "rule", "usage"]));
}

#[test]
fn a_plain_ask_to_show_gets_the_card_even_when_the_model_only_talks() {
    let _lock = serial();
    let (line, _) = instant("Show my usage", true);
    for local in [false, true] {
        let (mut chat, _helping) = make(local, two_rules());
        chat.day("2026-12-10", &[("com.apple.dt.Xcode", "Xcode", 3600)], &[("youtube.com", 1800)]);
        // Each of the six words, with the rules and with the usage, and a model that sends no tool.
        for word in ["show", "list", "see", "display", "open", "view"] {
            let (said, card) = turn(&mut chat, &format!("{word} my rules"), reply(LONG, json!([])));
            assert_eq!(said, spec::say("status.table_summary", &[("n", "2")]), "{}: {word}", form(local));
            assert!(card.is_some_and(|card| card.get("rules_table").is_some()), "{word}");
            let (said, card) = turn(&mut chat, &format!("{word} my usage"), reply(LONG, json!([])));
            assert_eq!(said, line, "{}: {word}", form(local));
            assert!(card.is_some_and(|card| card.get("usage_card").is_some()), "{word}");
        }
        let row = chat.last_row();
        assert_eq!((&row["tools"], row["asks"].as_u64()), (&json!(["show"]), Some(1)), "{row}");
        // A model that only looks up the whole Mac's time for "show my usage" still gets the card;
        // a look-up of one site keeps its answer in words.
        let whole_mac = json!([{"tool": "see_usage", "of": "mac", "period": "today"}]);
        let (said, card) = turn(&mut chat, "Can I see my usage for today?", reply("", whole_mac));
        assert_eq!(said, line, "{}", form(local));
        assert!(card.is_some_and(|card| card.get("usage_card").is_some()), "{}", form(local));
        let one_site = json!([{"tool": "see_usage", "of": "youtube.com", "period": "today"}]);
        let (_, card) = turn(&mut chat, "Show my usage of youtube.com today", reply("", one_site));
        assert!(!card.is_some_and(|card| card.get("usage_card").is_some()), "{}: a site look-up is answered in words", form(local));
        // A question that asks for no showing is still answered in the model's own words.
        let words = "Yes, Block YouTube runs on weekends too.";
        let (said, card) = turn(&mut chat, "Do my rules run on weekends", reply(words, json!([])));
        assert_eq!((said.as_str(), card), (words, None), "{}", form(local));
    }
}

#[test]
fn no_rules_an_unreadable_file_and_an_unknown_id_each_say_what_happened() {
    let _lock = serial();
    let (offer, _) = instant_without_rules();
    for local in [false, true] {
        // No rule yet: the app's offer to make the first one.
        let (mut chat, _helping) = make(local, vec![]);
        let (said, _) = turn(&mut chat, "Show me my rules", reply(LONG, json!([show("rules")])));
        assert_eq!(said, offer, "{}", form(local));
        // A rules file that is cut off halfway: said plainly, no card, no empty table.
        let (mut chat, _helping) = make(local, two_rules());
        let good = chat.bytes();
        std::fs::write(&chat.lab.thread.rules, &good[..good.len() / 2]).unwrap();
        let cut = chat.bytes();
        for call in [show("rules"), json!({"tool": "show", "what": "rule", "rule": "yt"})] {
            let (said, card) = turn(&mut chat, "Show me my rules", reply(LONG, json!([call])));
            assert_eq!((said.as_str(), card), (spec::say("errors.unreadable", &[]).as_str(), None), "{}", form(local));
        }
        assert_eq!(chat.bytes(), cut, "{}: a broken file is left as it is", form(local));
        // A day file that cannot be read: said plainly, no card.
        let (mut chat, _helping) = make(local, two_rules());
        chat.day("2026-12-10", &[], &[("youtube.com", 60)]);
        let dir = leko_core::services::usage_days::days_dir(&chat.lab.thread.rules);
        std::fs::write(dir.join("2026-12-10.json"), "{ not json").unwrap();
        let (said, card) = turn(&mut chat, "Show my usage", reply(LONG, json!([show("usage")])));
        assert_eq!((said, card), (spec::say("usage.unreadable", &[]), None), "{}", form(local));
        // An id that is not in the list is refused like any other unknown id.
        let bytes = chat.bytes();
        let unknown = |call: Value| {
            let (mut chat, _helping) = make(local, two_rules());
            let (said, card) = turn(&mut chat, "look at the nope one", reply(LONG, json!([call])));
            (said, card, chat.last_row()["model_fallback"].clone(), chat.asks())
        };
        let shown = unknown(json!({"tool": "show", "what": "rule", "rule": "nope"}));
        let other = unknown(json!({"tool": "turn_rule", "rule": "nope", "on": false}));
        assert_eq!(shown, other, "{}: the same refusal", form(local));
        assert!(shown.1.is_none() && !shown.0.contains("Banana"), "{}: {shown:?}", form(local));
        assert_eq!(chat.bytes(), bytes);
    }
}

/// What Instant says for "Do I have any rules?" with no rule at all.
fn instant_without_rules() -> (String, Option<Value>) {
    let mut chat = ChatLab::with(vec![]);
    chat.choose("instant");
    ask(&mut chat, "Do I have any rules?")
}

#[test]
fn a_change_wins_over_a_show_and_the_first_of_two_shows_is_shown() {
    let _lock = serial();
    for local in [false, true] {
        let (mut chat, _helping) = make(local, two_rules());
        chat.day("2026-12-10", &[("com.apple.dt.Xcode", "Xcode", 3600)], &[("youtube.com", 1800)]);
        // A change and a show: the change is done, in either order, and its own card is shown.
        let rename = json!({"tool": "rename_rule", "rule": "yt", "name": "Work focus"});
        let (said, card) = turn(&mut chat, "Rename Block YouTube to Work focus and show my rules", reply("Banana.", json!([rename, show("rules")])));
        assert!(!said.contains("Banana") && said.contains("Block YouTube"), "{}: {said}", form(local));
        assert_eq!(chat.saved()[0].name, "Block YouTube", "{}: the change waits for the user's yes", form(local));
        let card = card.expect("a card");
        assert!(card.get("rules_table").is_none(), "{}: not the table from before the change: {card}", form(local));
        assert_eq!(card["rule_form"]["rule_id"], "yt", "{}: the change's own card", form(local));
        assert_eq!(chat.last_row()["tools"], json!(["rename_rule", "show"]));
        chat.say("yes");
        assert_eq!(chat.saved()[0].name, "Work focus", "{}: the user's yes saved it", form(local));
        let off = json!({"tool": "turn_rule", "rule": "yt", "on": false});
        let (_, card) = turn(&mut chat, "Turn off Work focus and show my usage", reply("Banana.", json!([show("usage"), off])));
        assert!(chat.saved()[0].enabled, "{}: a question first", form(local));
        chat.say("yes");
        assert!(!chat.saved()[0].enabled, "{}", form(local));
        assert!(card.is_none_or(|card| card.get("usage_card").is_none()), "{}: not the usage card", form(local));
        // Two shows: the first one is shown.
        let (said, card) = turn(&mut chat, "Show me what you have", reply("Banana.", json!([show("rules"), show("usage")])));
        assert_eq!(said, spec::say("status.table_summary", &[("n", "2")]), "{}", form(local));
        assert!(card.is_some_and(|card| card.get("rules_table").is_some() && card.get("usage_card").is_none()));
        let (_, card) = turn(&mut chat, "Show me what you have", reply("Banana.", json!([show("usage"), show("rules")])));
        assert!(card.is_some_and(|card| card.get("usage_card").is_some()), "{}", form(local));
    }
}
