//! Changes a picked cloud model asks for: the app makes them and reports them in its own words.

use leko_core::models::{Pass, PassCap, PassLength, PassRequirement, Seal, Target, TimeBasedSchedule};
use leko_core::TechnologyManagementRule;
use leko_voice::dialog::actions::turn_clock::TurnClock;
use leko_voice::seal_gate::run_at;
use serde_json::{json, Value};

use crate::lab::{reply, youtube, ChatLab};
use crate::scripted_thread::{serial, site_rule};

/// The model's claim on every change turn; it must never be shown.
const CLAIM: &str = "Banana, I did it all.";

fn change(chat: &mut ChatLab, text: &str, call: Value) -> String {
    let asks = chat.asks();
    let said = chat.say_to(text, reply(CLAIM, json!([call])));
    assert_eq!(chat.asks(), asks + 1, "one ask for a change");
    assert!(!said.is_empty() && !said.contains("Banana") && !said.contains("Instant answered"), "{said:?}");
    said
}

/// The user's own yes to the draft or question the change opened: the app reads it, no model is asked.
fn yes(chat: &mut ChatLab) -> String {
    let asks = chat.asks();
    let said = chat.say("yes");
    assert_eq!(chat.asks(), asks, "the yes started no tool");
    said
}

fn sites(rule: &TechnologyManagementRule) -> Vec<String> {
    match &rule.target {
        Target::SpecificWebsites { sites } => sites.clone(),
        other => panic!("not a site rule: {other:?}"),
    }
}

#[test]
fn an_add_rule_call_creates_the_rule_and_the_app_reports_it() {
    let _lock = serial();
    let mut chat = ChatLab::new();
    let call = json!({"tool": "add_rule", "sites": ["https://www.reddit.com/", "news.ycombinator.com"], "days": [1, 2, 3, 4, 5], "start": "09:00", "end": "17:30"});
    let said = change(&mut chat, "keep me off reddit and hacker news at work", call);
    assert_eq!(chat.saved().len(), 1, "a draft first: {said}");
    yes(&mut chat);
    let saved = chat.saved();
    assert_eq!(saved.len(), 2, "{said}");
    assert_eq!(sites(&saved[1]), ["reddit.com", "news.ycombinator.com"]);
    assert!(saved[1].enabled && saved[1].seal == Seal::NoSeal);
    let TimeBasedSchedule::RoutineSchedule { .. } = &saved[1].schedule.time_based else { panic!("{:?}", saved[1].schedule) };
    let schedule = serde_json::to_string(&saved[1].schedule).unwrap();
    assert!(schedule.contains("540") && schedule.contains("1050"), "{schedule}");
    assert!(said.to_lowercase().contains("reddit"), "the app names what is blocked: {said}");
    assert_eq!(chat.open_node().as_deref(), Some("rule_applied"), "the buttons of a new rule are offered");
    chat.lab.thread.ctx.dialog.frame.expire();
    // An app is found by its name on this Mac, for a set time.
    chat.lab.thread.install(&[("Steam", "com.example.steam")], &[]);
    let said = change(&mut chat, "no games for an hour", json!({"tool": "add_rule", "apps": ["steam"], "minutes": 60}));
    yes(&mut chat);
    let saved = chat.saved();
    assert_eq!(saved.len(), 3, "{said}");
    assert_eq!(saved[2].target, Target::SpecificApps { apps: vec!["com.example.steam".into()] });
    assert!(matches!(saved[2].schedule.time_based, TimeBasedSchedule::OneTimeSchedule { .. }), "{:?}", saved[2].schedule);
}

#[test]
fn a_change_by_rule_id_changes_the_rule_and_the_app_reports_it() {
    let _lock = serial();
    let other = site_rule("news", "Block News", &["cnn.com"], true);
    let mut chat = ChatLab::with(vec![youtube(Seal::NoSeal), other.clone()]);
    let question = change(&mut chat, "give me my videos back", json!({"tool": "turn_rule", "rule": "yt", "on": false}));
    assert!(chat.saved()[0].enabled && question.contains("Block YouTube"), "a question first: {question}");
    let said = yes(&mut chat);
    assert!(!chat.saved()[0].enabled && said.contains("Block YouTube"), "{said}");
    // "Undo" takes the model's change back in the app itself; the tool has no undo and is not asked.
    let asks = chat.asks();
    let said = chat.say("Undo.");
    assert!(chat.saved()[0].enabled, "{said}");
    assert_eq!(chat.asks(), asks);
    change(&mut chat, "off again", json!({"tool": "turn_rule", "rule": "yt", "on": false}));
    yes(&mut chat);
    change(&mut chat, "ok put it back", json!({"tool": "turn_rule", "rule": "yt", "on": true}));
    let said = yes(&mut chat);
    assert!(chat.saved()[0].enabled && said.contains("Block YouTube"), "{said}");
    change(&mut chat, "call it Video time", json!({"tool": "rename_rule", "rule": "yt", "name": "Video time"}));
    assert_eq!(chat.saved()[0].name, "Block YouTube", "waiting on the card");
    let said = yes(&mut chat);
    assert_eq!(chat.saved()[0].name, "Video time");
    assert!(said.contains("Video time"), "{said}");
    change(&mut chat, "also reddit", json!({"tool": "add_sites", "rule": "yt", "sites": ["reddit.com"]}));
    let said = yes(&mut chat);
    assert_eq!(sites(&chat.saved()[0]), ["youtube.com", "reddit.com"], "{said}");
    assert!(said.contains("Video time"), "{said}");
    change(&mut chat, "not reddit after all", json!({"tool": "remove_sites", "rule": "yt", "sites": ["reddit.com"]}));
    let said = yes(&mut chat);
    assert_eq!(sites(&chat.saved()[0]), ["youtube.com"], "{said}");
    let call = json!({"tool": "set_schedule", "rule": "yt", "days": [6, 7], "start": "10:00", "end": "12:00"});
    change(&mut chat, "only weekend mornings", call);
    let said = yes(&mut chat);
    let schedule = serde_json::to_string(&chat.saved()[0].schedule).unwrap();
    assert!(schedule.contains("600") && schedule.contains("720"), "{said} {schedule}");
    // Two changes to one rule wait together on its card and are saved by one yes.
    let both = json!([{"tool": "rename_rule", "rule": "yt", "name": "Clips"}, {"tool": "add_sites", "rule": "yt", "sites": ["x.com"]}]);
    let said = chat.say_to("add x, and call it Clips", reply(CLAIM, both));
    assert!(chat.saved()[0].name == "Video time" && !said.contains("Banana"), "{said}");
    yes(&mut chat);
    assert!(chat.saved()[0].name == "Clips" && sites(&chat.saved()[0]).contains(&"x.com".to_string()));
    assert_eq!(chat.saved()[1], other, "the other rule is as it was");
    change(&mut chat, "not x", json!({"tool": "remove_sites", "rule": "yt", "sites": ["x.com"]}));
    yes(&mut chat);
    // Taking the last site away would leave an empty rule, so the app asks before deleting it.
    let said = change(&mut chat, "drop youtube from it", json!({"tool": "remove_sites", "rule": "yt", "sites": ["youtube.com"]}));
    assert_eq!((chat.saved().len(), chat.open_node().as_deref()), (2, Some("confirm_delete")), "{said}");
}

#[test]
fn seal_pass_and_pomodoro_by_id_match_the_spoken_commands() {
    let _lock = serial();
    let plain = || youtube(Seal::NoSeal);
    let earned = |wait_seconds| {
        let mut rule = plain();
        rule.pass = Pass::EarnPass {
            requirement: PassRequirement::CountdownPass { wait_seconds },
            length: PassLength::TimedPass { minutes: 10 },
            cap: PassCap::LimitedPasses { max_per_window: 1 },
        };
        rule
    };
    let pomodoro = || {
        let mut rule = plain();
        rule.schedule.time_based = TimeBasedSchedule::PomodoroSchedule { work_minutes: 25, break_minutes: 5, cycles: 4, started_at: None };
        rule
    };
    let cases = [
        // A seal is the app's own question first (see tests/model_drafts), so it is not run here.
        ("ask_pass", "give me a pass for youtube.com", plain()),
        ("ask_pass", "give me a pass for youtube.com", earned(0)),
        ("ask_pass", "give me a pass for youtube.com", earned(600)),
        ("start_pomodoro", "start pomodoro for youtube.com", plain()),
        ("start_pomodoro", "start pomodoro for youtube.com", pomodoro()),
    ];
    for (tool, spoken, rule) in cases {
        // The lab made last is the one whose fake tool is found.
        let by_voice = ChatLab::with(vec![rule.clone()]);
        let mut chat = ChatLab::with(vec![rule]);
        let now = by_voice.clock.proof_now();
        // Twice: the second time finds a seal, a used pass or a running session.
        for _ in 0..2 {
            let want = run_at(spoken, Some("youtube.com".into()), &by_voice.lab.thread.rules, &now).unwrap();
            assert_eq!(change(&mut chat, "do that for my videos", json!({"tool": tool, "rule": "yt"})), want, "{tool}");
            assert_eq!(chat.saved(), by_voice.saved(), "{tool}: the same saved rule");
        }
        let passes = |lab: &ChatLab| std::fs::read(leko_core::services::pass_state::state_path(&lab.lab.thread.rules)).ok();
        assert_eq!(passes(&chat), passes(&by_voice), "{tool}: the same pass file");
    }
}

#[test]
fn delete_waits_for_the_apps_own_yes() {
    let _lock = serial();
    let delete = || json!({"tool": "delete_rule", "rule": "yt"});
    let mut chat = ChatLab::new();
    let before = chat.bytes();
    let question = change(&mut chat, "get rid of my video rule", delete());
    assert!(question.contains('?') && question.to_lowercase().contains("youtube"), "{question}");
    assert_eq!(chat.open_node().as_deref(), Some("confirm_delete"));
    assert_eq!(chat.bytes(), before, "nothing is deleted yet");
    let kept = chat.say("no");
    assert_eq!((chat.asks(), chat.bytes() == before), (1, true), "a no keeps the rule and starts no tool: {kept}");
    change(&mut chat, "get rid of my video rule", delete());
    let gone = chat.say("yes");
    assert_eq!(chat.asks(), 2, "the yes started no tool");
    assert!(chat.saved().is_empty(), "{gone}");
    // The buttons under the deleted rule do not hold up the talk, and undo still brings it back.
    assert_eq!(chat.say_to("I keep getting distracted, any ideas?", reply("What pulls you away?", json!([]))), "What pulls you away?");
    assert_eq!(chat.asks(), 3);
    let back = chat.say("undo");
    assert_eq!((chat.asks(), chat.saved().len()), (3, 1), "{back}");
}
