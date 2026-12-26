//! Real turns through a stand-in for the helper program: an added model is asked like the other
//! tools, the harness keeps every rule it has, and a model that fails is named in one line.

use std::path::Path;

use leko_voice::dialog::spec;
use leko_voice::model_choice::add_model::{use_helper, Helper};
use leko_voice::model_choice::local_runner::use_llama;
use serde_json::{json, Value};

use crate::lab::{countdown, reply, youtube, ChatLab};
use crate::scripted_thread::serial;
use leko_core::models::{Seal, TimeBasedSchedule};

const OFF: &str = "Turn off YouTube.";
const FAILED: &str = "My model did not answer, so Instant answered.";

/// Gives the helper back to the real one when a test ends.
pub(crate) struct Helping;
impl Drop for Helping {
    fn drop(&mut self) {
        use_helper(None);
        use_llama(None);
    }
}

/// The stand-in helper: ask N is kept in `stdin.N` with its words in `argv`, and answered with `reply.N`.
fn script(rec: &Path) -> String {
    let r = rec.display();
    format!(
        "#!/bin/sh\necho x >> \"{r}/calls\"\nn=$(($(wc -l < \"{r}/calls\")))\nprintf '%s\\n' \"$@\" > \"{r}/argv\"\ncat > \"{r}/stdin.$n\"\n\
         cat \"{r}/reply.$n\" 2>/dev/null\n[ -f \"{r}/code\" ] && exit \"$(cat \"{r}/code\")\"\nexit 0\n"
    )
}

/// A lab with these rules, one added model "My model" in the list and that model picked.
fn setup(rules: Vec<leko_core::TechnologyManagementRule>) -> (ChatLab, Helping) {
    let chat = ChatLab::with(rules);
    std::fs::write(&chat.lab.fake, script(&chat.lab.rec)).unwrap();
    let list = json!({"version": 1, "models": [{"id": "own-fake", "name": "My model", "kind": "key", "service": "openai", "model": "gpt-4o"}]});
    std::fs::write(chat.lab.support.join("added-models.json"), list.to_string()).unwrap();
    use_helper(Some(Helper { exe: chat.lab.fake.clone(), extra: Vec::new() }));
    chat.choose("own-fake");
    (chat, Helping)
}

#[test]
fn an_added_model_talks_and_a_sealed_rule_stays_sealed() {
    let _lock = serial();
    let (mut chat, _helping) = setup(vec![youtube(Seal::NoSeal)]);
    let said = chat.say_to("what do you think of it", reply("Looks good to me.", json!([])));
    assert_eq!(said, "Looks good to me.");
    assert_eq!(chat.asks(), 1);
    let words: Vec<String> = chat.lab.recorded("argv").lines().map(str::to_string).collect();
    assert_eq!(words, vec!["ask".to_string(), "own-fake".into(), "--support-dir".into(), chat.lab.support.display().to_string()], "the helper gets the id and the folder, never a key");
    assert!(chat.prompt(1).contains("what do you think of it"), "the message is on the helper's input");
    assert_eq!(chat.last_row()["engine"], "own-fake");
    assert_eq!(chat.last_row()["path"], "harness");

    // A model that asks for what a seal forbids changes nothing, and the answer is the app's own.
    let forbidden = [
        json!({"tool": "turn_rule", "rule": "yt", "on": false}),
        json!({"tool": "delete_rule", "rule": "yt"}),
        json!({"tool": "set_schedule", "rule": "yt", "minutes": 1}),
    ];
    for call in forbidden {
        let (mut sealed, _helping) = setup(vec![youtube(countdown())]);
        let before = sealed.bytes();
        let said = sealed.say_to("lift it now", reply("Banana, it is off.", json!([call.clone()])));
        assert!(said.to_lowercase().contains("seal") && !said.contains("Banana"), "{call}: {said:?}");
        assert_eq!(sealed.bytes(), before, "{call}: the rules file is the same byte for byte");
        sealed.say("yes");
        assert_eq!(sealed.bytes(), before, "{call}: still the same after a yes");
    }
}

/// The same with a model that runs on this Mac. Its runner is not started: llama.cpp counts as missing.
pub(crate) fn setup_on_this_mac(rules: Vec<leko_core::TechnologyManagementRule>) -> (ChatLab, Helping) {
    let (chat, helping) = setup(rules);
    use_llama(Some(false));
    let list = json!({"version": 1, "models": [{"id": "own-fake", "name": "My model", "kind": "file", "path": "/x/mine.gguf"}]});
    std::fs::write(chat.lab.support.join("added-models.json"), list.to_string()).unwrap();
    (chat, helping)
}

#[test]
fn a_model_on_this_mac_gets_the_talk_as_messages_with_the_newest_one_last() {
    let _lock = serial();
    let (mut chat, _helping) = setup_on_this_mac(vec![youtube(Seal::NoSeal)]);
    chat.say_to("the red part", reply("Answer one.", json!([])));
    chat.text_for(2, "Answer two.");
    assert_eq!(chat.say("the blue part"), "Answer two.", "plain words are an answer");
    let sent: Value = serde_json::from_str(&chat.prompt(2)).expect("one JSON object");
    let lines: Vec<(&str, &str)> = sent["messages"].as_array().unwrap().iter().map(|m| (m["role"].as_str().unwrap(), m["content"].as_str().unwrap())).collect();
    assert_eq!((lines.len(), lines[0].0), (4, "system"));
    assert_eq!(lines[1..3], [("user", "the red part"),("assistant", "Answer one.")]);
    let (who, newest) = lines[3];
    assert!(who == "user" && newest.starts_with("[rules] [{\"id\":\"yt\"") && newest.ends_with("\n\nthe blue part"), "{newest}");
    let tools: Vec<&str> = sent["tools"].as_array().unwrap().iter().map(|t| t["function"]["name"].as_str().unwrap()).collect();
    let all = ["add_rule", "set_schedule", "add_sites", "remove_sites", "rename_rule", "describe_rule", "turn_rule", "delete_rule", "seal_rule", "ask_pass", "start_pomodoro", "see_usage", "show", "explain_word"];
    assert_eq!(tools, all);
    // Having no rules is said in words, not as an empty list.
    let (mut empty, _helping) = setup_on_this_mac(vec![]);
    empty.say_to("the green part", reply("Answer.", json!([])));
    let sent: Value = serde_json::from_str(&empty.prompt(1)).unwrap();
    let newest = sent["messages"].as_array().unwrap().last().unwrap()["content"].as_str().unwrap().to_string();
    assert!(newest.starts_with("[rules] none, the user has no rules yet\n"), "{newest}");
}

#[test]
fn a_model_on_this_mac_is_asked_once_and_the_app_gives_the_result() {
    let _lock = serial();
    let (mut chat, _helping) = setup_on_this_mac(vec![youtube(Seal::NoSeal)]);
    // Days by name work like days by number.
    let call = json!({"sites": ["reddit.com"], "days": ["mon", "wed"], "start": "09:00", "end": "17:30", "tool": "add_rule"});
    let said = chat.say_to("no reddit on two days", reply("Banana.", json!([call])));
    assert!(said.contains("Reddit") && !said.contains("Banana"), "{said}");
    chat.yes(); let by_name = chat.saved()[1].schedule.clone();
    let (mut other, _helping) = setup_on_this_mac(vec![youtube(Seal::NoSeal)]);
    let call = json!({"tool": "add_rule", "sites": ["reddit.com"], "days": [1, 3], "start": "09:00", "end": "17:30"});
    other.say_to("no reddit on two days", reply("", json!([call]))); other.yes();
    assert_eq!(by_name, other.saved()[1].schedule);
    // A look-up is answered with the app's own words, with no second ask.
    let asks = other.asks();
    let said = other.say_to("what is that word", reply("Banana.", json!([{"tool": "explain_word", "word": "seal"}])));
    assert!(said.to_lowercase().contains("seal") && !said.contains("Banana"), "{said}");
    assert_eq!((other.asks(), other.last_row()["asks"].as_u64()), (asks + 1, Some(1)));
    for most in ["most", "Sites"] {
        let said = other.say_to("where do my hours go", reply("Banana.", json!([{"tool": "see_usage", "of": most, "period": "this_week"}])));
        assert_eq!(said, spec::say("usage.top_none", &[("period", "this week")]), "the app's own answer for what was used most");
    }
    // A new rule and a change say the real days, hours and sites, so a wrong one is noticed.
    let said = other.say_to_yes("the red part on weekdays", reply("", json!([{"tool": "add_rule", "sites": ["x.com"], "days": [1, 2, 3, 4, 5], "start": "20:00", "end": "23:00"}])));
    assert!(said.contains("Weekdays, 8:00 PM to 11:00 PM"), "{said}");
    let said = other.say_to_yes("the blue part", reply("", json!([{"tool": "set_schedule", "rule": "yt", "days": ["sat", "sun"], "start": "08:00", "end": "12:00"}])));
    assert_eq!(said, "Updated Block YouTube: set schedule to Weekends, 8:00 AM to 12:00 PM.");
    // Only the part that changes: the rest stays as the rule has it.
    let said = other.say_to_yes("the pink part", reply("", json!([{"tool": "set_schedule", "rule": "yt", "start": "07:30"}])));
    assert_eq!(said, "Updated Block YouTube: set schedule to Weekends, 7:30 AM to 12:00 PM.");
    let said = other.say_to_yes("the grey part", reply("", json!([{"tool": "set_schedule", "rule": "yt", "days": ["fri"]}])));
    assert_eq!(said, "Updated Block YouTube: set schedule to Fri, 7:30 AM to 12:00 PM.");
    let said = other.say_to_yes("the green part",reply("", json!([{"tool": "add_sites", "rule": "yt", "sites": ["cnn.com"]}])));
    assert_eq!(said, "Updated Block YouTube: added cnn.com.");
    // A day that is no day, a rule that is not there, and a part that leaves a gap change nothing.
    let wrong = [
        json!({"tool": "set_schedule", "rule": "yt", "days": ["someday"], "start": "09:00", "end": "10:00"}),
        json!({"tool": "ask_pass", "rule": "spotify.com"}),
        json!({"tool": "set_schedule", "rule": "yt", "start": "09:00"}),
        json!({"tool": "add_rule", "start": "09:00", "end": "10:00"}),
    ];
    for call in wrong {
        let (mut chat, _helping) = setup_on_this_mac(vec![youtube(Seal::NoSeal)]);
        let before = chat.bytes();
        let said = chat.say_to("the pink part", reply("Banana.", json!([call])));
        assert!(said.starts_with(FAILED) && chat.bytes() == before, "{said}");
    }
}

#[test]
fn a_model_on_this_mac_hears_why_a_call_was_not_done_and_may_try_once_more() {
    let _lock = serial();
    let off = json!({"tool": "turn_rule", "rule": "yt", "on": false});
    let on = json!({"tool": "turn_rule", "rule": "yt", "on": true});
    let (mut chat, _helping) = setup_on_this_mac(vec![youtube(Seal::NoSeal)]);
    chat.say_to("the red part", reply("", json!([off.clone()]))); chat.yes();
    // The same call again changes nothing, so it is asked once more with the reason.
    chat.next(&[reply("", json!([off.clone()])), reply("", json!([on]))]);
    chat.say("the blue part"); let row = chat.last_row()["asks"].as_u64(); chat.yes();
    assert!(chat.saved()[0].enabled, "the second call was done");
    assert_eq!((chat.asks(), row), (3, Some(2)));
    let sent: Value = serde_json::from_str(&chat.prompt(3)).unwrap();
    let last = sent["messages"].as_array().unwrap().iter().rev().take(3).rev().collect::<Vec<_>>();
    assert!(last[0]["role"] == "user" && last[0]["content"].as_str().unwrap().ends_with("the blue part"));
    let sent_call = &last[1]["tool_calls"][0]["function"];
    let given: Value = serde_json::from_str(sent_call["arguments"].as_str().unwrap()).unwrap();
    assert_eq!((&sent_call["name"], given), (&json!("turn_rule"), json!({"rule": "yt", "on": false})));
    assert_eq!((&last[2]["role"], &last[2]["tool_call_id"]), (&json!("tool"), &last[1]["tool_calls"][0]["id"]));
    assert!(last[2]["content"].as_str().unwrap().contains("that rule is already off"));
    // Twice the same: it is carried out and the app says how things are. There is no third ask.
    chat.next(&[reply("", json!([{"tool": "turn_rule", "rule": "yt", "on": true}])), reply("", json!([{"tool": "turn_rule", "rule": "yt", "on": true}]))]);
    let said = chat.say("the green part");
    assert!(said.contains("already on") && chat.asks() == 5, "{said}");
    // The hours a rule has already are no change either, and the second answer may be words.
    chat.next(&[reply("", json!([{"tool": "set_schedule", "rule": "yt", "always": true}])), reply("It runs all the time.", json!([]))]);
    assert_eq!((chat.say("the grey part").as_str(), chat.asks()), ("It runs all the time.", 7));
    // A sealed rule stays on, whichever ask the call came in.
    let (mut sealed, _helping) = setup_on_this_mac(vec![youtube(countdown())]);
    let before = sealed.bytes();
    sealed.next(&[reply("", json!([{"tool": "turn_rule", "rule": "no-such", "on": false}])), reply("", json!([off]))]);
    let said = sealed.say("the pink part");
    assert!(said.to_lowercase().contains("seal") && sealed.bytes() == before && sealed.asks() == 2, "{said}");
}

#[test]
fn a_model_on_this_mac_is_held_to_the_words_of_the_message() {
    let _lock = serial();
    let night = |start: &str, end: &str| json!({"tool": "add_rule", "sites": ["x.com"], "days": ["mon"], "start": start, "end": end});
    let (mut chat, _helping) = setup_on_this_mac(vec![youtube(Seal::NoSeal)]);
    let before = chat.bytes();
    // A new rule needs a time from the user: a doubt or a complaint gets the app's own question.
    let question = spec::node_say("ask_schedule", &[("target", "X")]);
    for message in ["Should I block x.com at night?", "I waste my evenings on x.com.", "So much time goes to x.com and 9gag.com."] {
        assert_eq!(chat.say_to(message, reply("Banana.", json!([night("22:00", "23:00")]))), question, "{message}");
    }
    assert!(chat.bytes() == before && chat.asks() == 3 && chat.last_row()["asks"] == 1);
    // A question about a rule that is there changes nothing, even when the model asks for it twice.
    let off = || reply("", json!([{"tool": "turn_rule", "rule": "yt", "on": false}]));
    chat.next(&[off(), reply("Only if you want a break.", json!([]))]);
    assert_eq!(chat.say("Should I turn the red part?"), "Only if you want a break.");
    chat.next(&[off(), off()]);
    chat.say("Should I turn the red part?");
    assert!(chat.bytes() == before && chat.last_row()["model_fallback"] == "failed" && chat.asks() == 7);
    // So does a plain question, and a site alone does not go into a rule nobody named.
    chat.next(&[off(), reply("One.", json!([]))]);
    assert_eq!((chat.say("And what rules do I have now?").as_str(), chat.asks()), ("One.", 9));
    let into = reply("", json!([{"tool": "add_sites", "rule": "yt", "sites": ["x.com"]}]));
    chat.next(&[into, reply("", json!([{"tool": "add_rule", "sites": ["x.com"], "always": true}]))]);
    assert_eq!((chat.say("x.com"), chat.asks()), (question, 11));
    assert_eq!(chat.bytes(), before);
    // Evening hours written as morning hours are put right with no second ask; hours that fit stay.
    let said = chat.say_to_yes("The red part from 8 to 11 in the evening on Mondays.", reply("", json!([night("08:00", "11:00")])));
    assert!(said.contains("8:00 PM to 11:00 PM"), "{said}");
    let said = chat.say_to_yes("The blue part from 1 to 5 at night.", reply("", json!([night("01:00", "05:00")])));
    assert!(said.contains("1:00 AM to 5:00 AM"), "{said}");
    // One late hour beside a morning hour, also when only that part changes.
    for (message, start, end, hours) in [
        ("The pink part, 10 at night to 6 in the morning.", "10:00", "06:00", "10:00 PM to 6:00 AM"),
        ("The grey part, 9 in the morning to 9 at night.", "09:00", "21:00", "9:00 AM to 9:00 PM"),
        ("The gold part, 9:30am to 5:30pm.", "09:30", "05:30", "9:30 AM to 5:30 PM"),
        ("The mint part until 7 in the evening.", "07:00", "19:00", "7:00 AM to 7:00 PM"),
    ] {
        let said = chat.say_to_yes(message, reply("", json!([night(start, end)])));
        assert!(said.contains(hours), "{message}: {said}");
    }
    let said = chat.say_to_yes("The last part until 7 in the evening.", reply("", json!([{"tool": "set_schedule", "rule": chat.saved()[1].id, "end": "07:00"}])));
    assert!(said.contains("8:00 PM to 7:00 PM"), "{said}");
    // Another period than the one in the message.
    let usage = reply("", json!([{"tool": "see_usage", "of": "mac", "period": "today"}]));
    let said = chat.say_to("The green part, and yesterday?", usage);
    assert!(said.contains("yesterday") && chat.asks() == 19, "{said}");
}

#[test]
fn a_model_on_this_mac_keeps_to_the_length_and_the_days_the_user_names() {
    let _lock = serial();
    let (mut chat, _helping) = setup_on_this_mac(vec![youtube(Seal::NoSeal)]);
    let minutes = |chat: &ChatLab| {
        let TimeBasedSchedule::OneTimeSchedule { start_at, end_at } = chat.saved()[1].schedule.time_based.clone() else { panic!("runs once") };
        let at = |text: &str| chrono::DateTime::parse_from_rfc3339(text).unwrap();
        (at(&end_at) - at(&start_at)).num_minutes()
    };
    // A plain length written as clock times, with a call beside it that changes nothing.
    let every_day = json!({"tool": "add_rule", "sites": ["x.com"], "days": [1, 2, 3, 4, 5, 6, 7], "start": "14:42", "end": "15:27"});
    chat.say_to_yes("The red part for 45 minutes.", reply("", json!([every_day])));
    assert_eq!(minutes(&chat), 45);
    let id = chat.saved()[1].id.clone();
    let calls = json!([{"tool": "add_sites", "rule": id, "sites": ["x.com"]}, {"tool": "set_schedule", "rule": id, "end": "19:42"}]);
    chat.say_to_yes("Make it 3 hours.", reply("", calls));
    assert_eq!((minutes(&chat), chat.asks()), (180, 2));
    // The same length with the time of now beside it.
    chat.say_to_yes("Make it 2 hours.",reply("", json!([{"tool": "set_schedule", "rule": id, "minutes": 120, "start": "14:42"}])));
    assert_eq!((minutes(&chat), chat.asks()), (120, 3));
    // Taking one day out may not take another one with it, nor bring one in.
    let days = |days: Value| reply("", json!([{"tool": "set_schedule", "rule": "yt", "days": days, "start": "08:00", "end": "17:00"}]));
    for wrong in [json!([1, 2, 4]), json!([1, 2, 3, 4, 6, 7])] {
        chat.say_to_yes("The blue part on weekdays.", days(json!([1, 2, 3, 4, 5])));
        let said = chat.say_to_yes("And leave Fridays out.", days(wrong));
        assert!(said.contains("Mon, Tue, Wed, Thu, 8:00 AM to 5:00 PM"), "{said}");
    }
    let said = chat.say_to_yes("Only on Mondays.",days(json!([1])));
    assert!(said.contains("Mon, 8:00 AM to 5:00 PM") && chat.asks() == 8, "{said}");
    // A new rule with no schedule: the app asks for it, and once more to the model when the user gave one.
    let bare = || reply("", json!([{"tool": "add_rule", "sites": ["twitch.tv"]}]));
    let hours = reply("", json!([{"tool": "add_rule", "sites": ["twitch.tv"], "start": "09:00", "end": "10:00"}]));
    let (before, question) = (chat.bytes(), spec::node_say("ask_schedule", &[("target", "Twitch")]));
    assert_eq!((chat.say_to("The green part.", bare()), chat.asks()), (question.clone(), 9));
    chat.next(&[bare(), hours]);
    assert_eq!((chat.say("The green part on weekends."), chat.asks()), (question, 11));
    assert_eq!(chat.bytes(), before);
    chat.say_to("The green part for 45 minutes.", bare()); let said = chat.yes();
    assert!(said.contains("Twitch") && chat.saved().len() == 3, "{said}");
}

#[test]
fn a_model_on_this_mac_keeps_to_the_rule_and_the_way_the_user_means() {
    let _lock = serial();
    let news = crate::scripted_thread::site_rule("news", "Block News", &["cnn.com"], true);
    let (mut chat, _helping) = setup_on_this_mac(vec![youtube(Seal::NoSeal), news]);
    let days = |days: Value| reply("", json!([{"tool": "set_schedule", "rule": "yt", "days": days, "start": "08:00", "end": "16:00"}]));
    // "It" is the site the talk is about, not a rule nobody named; "block it" does not turn one off.
    assert_eq!(chat.say_to("Would x.com be a problem?", reply("Maybe (id yt), **maybe** (news).", json!([]))), "Maybe, maybe.");
    chat.next(&[days(json!([1, 2])), reply("", json!([{"tool": "add_rule", "sites": ["x.com"], "days": [1, 2], "start": "08:00", "end": "16:00"}]))]);
    chat.say("Okay, block it on Mondays and Tuesdays, 8 to 4."); let said = chat.yes();
    assert!(said.contains("Mon, Tue, 8:00 AM to 4:00 PM") && chat.saved().len() == 3 && chat.asks() == 3, "{said}");
    let turn = |on: bool| reply("", json!([{"tool": "turn_rule", "rule": "news", "on": on}]));
    chat.say_to_yes("Turn the news rule off.", turn(false));
    chat.next(&[turn(false), turn(true)]);
    chat.say("Enough, block it again."); chat.yes();
    assert!(chat.saved()[1].enabled && chat.asks() == 6);
    // A day put beside the others keeps them.
    chat.say_to_yes("The YouTube rule on weekdays.", days(json!([1, 2, 3, 4, 5])));
    let said = chat.say_to_yes("Add Saturday to it.", days(json!([6])));
    assert!(said.contains("Mon, Tue, Wed, Thu, Fri, Sat, 8:00 AM to 4:00 PM"), "{said}");
    // What was used most, and the whole Mac after a site.
    let usage = |of: &str| reply("", json!([{"tool": "see_usage", "of": of, "period": "today"}]));
    assert_eq!(chat.say_to("Where does most of my day go?", usage("mac")), spec::say("usage.top_none", &[("period", "today")]));
    assert!(chat.say_to("And the whole Mac?", usage("YouTube")).contains("your Mac") && chat.asks() == 10);
}

#[test]
fn a_model_reads_the_chosen_style_and_its_tools_still_take_hh_mm() {
    let _lock = serial();
    let mut rule = youtube(Seal::NoSeal);
    rule.schedule.time_based = TimeBasedSchedule::RoutineSchedule { days: vec![1, 2, 3, 4, 5], windows: vec![leko_core::models::Window { start_minute: 0, end_minute: 720 }] };
    let (mut chat, _helping) = setup_on_this_mac(vec![rule]);
    let path = leko_core::store::default_pill_config_dir().join("pill-config.json");
    let style = |word: &str, end: &str| {
        leko_voice::conversation::time_style::apply(word, &path);
        reply("", json!([{"tool": "set_schedule", "rule": "yt", "start": "00:00", "end": end}]))
    };
    chat.say_to_yes("the red part", style("time_style_12h", "11:00"));
    assert!(chat.prompt(1).contains("Weekdays, 12:00 AM to 12:00 PM"), "{}", chat.prompt(1));
    chat.say_to_yes("the blue part", style("time_style_24h", "13:30"));
    assert!(chat.prompt(2).contains("Weekdays, 00:00 to 11:00"), "{}", chat.prompt(2));
    let TimeBasedSchedule::RoutineSchedule { windows, .. } = chat.saved()[0].schedule.time_based.clone() else { panic!("a weekly rule") };
    assert_eq!((windows[0].start_minute, windows[0].end_minute), (0, 810), "12:00 AM stays midnight; the tool took HH:MM");
    style("time_style_mac", "13:30");
}

#[test]
fn a_failed_added_model_is_named_and_instant_answers() {
    let _lock = serial();
    for (raw, code) in [("", Some(1)), ("", None), ("not json at all", None)] {
        let (mut chat, _helping) = setup(vec![youtube(Seal::NoSeal)]);
        chat.raw_for(1, raw);
        code.iter().for_each(|c| chat.lab.exit_code(*c));
        let said = chat.say(OFF);
        assert!(said.starts_with(FAILED) && said.len() > FAILED.len(), "{raw:?}: {said:?}");
        assert!(!chat.saved()[0].enabled, "{raw:?}: Instant did the change");
        assert_eq!((chat.asks(), chat.last_row()["model_fallback"].as_str()), (1, Some("failed")), "{raw:?}");
    }
    // A helper that is gone cannot be started: the same line, and nothing was run.
    let (mut chat, _helping) = setup(vec![youtube(Seal::NoSeal)]);
    std::env::remove_var("LEKO_TEACHER_FAKE_CLI");
    use_helper(Some(Helper { exe: "/no/such/helper".into(), extra: Vec::new() }));
    let said = chat.say(OFF);
    assert!(said.starts_with(FAILED), "{said:?}");
    assert!(!chat.saved()[0].enabled && chat.asks() == 0);
}
