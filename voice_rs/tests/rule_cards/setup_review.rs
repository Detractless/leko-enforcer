use crate::Thread;

/// A thread with Xcode installed, at the first question of a guided setup of an apps rule.
fn apps_thread() -> Thread {
    let mut t = Thread::open();
    t.install(&[("Xcode", "com.apple.dt.Xcode")]);
    t.walk(&["make a rule", "apps", "specific apps"]);
    assert_eq!(t.node(), "pick_app");
    t
}

/// Answers each question the way a user would until the review stage opens; returns the nodes asked.
fn to_review(t: &mut Thread) -> Vec<String> {
    let mut asked = vec![t.node()];
    for _ in 0..8 {
        let said = match t.node().as_str() {
            "pick_app" => "xcode",
            "ask_schedule" => "time based",
            "ask_schedule_kind" | "ask_time_kind" => "always on",
            "ask_penalty" => "force close",
            "ask_rule_name" => "use suggested name",
            "review_rule" => break,
            other => panic!("unexpected question {other}: {:?}", t.payload()),
        };
        t.say(said);
        asked.push(t.node());
    }
    asked
}

fn form(t: &Thread) -> serde_json::Value {
    t.payload().expect("a payload")["rule_form"].clone()
}

/// AC-001: "Guided setup stops at a review stage; only Save Rule saves."
#[test]
fn setup_stops_at_review_and_saves_only_on_save_rule() {
    let mut t = apps_thread();
    let asked = to_review(&mut t);
    assert_eq!(t.node(), "review_rule", "asked {asked:?}");
    assert!(t.saved().is_empty(), "review saves nothing");
    // The form carries the stage and the done steps in the order they were asked.
    let card = form(&t);
    assert_eq!(card["stage"], "review");
    let done: Vec<&str> = card["done"].as_array().unwrap().iter().filter_map(|d| d["field"].as_str()).collect();
    assert_eq!(done, ["target", "schedule", "penalty", "name"], "{card}");
    assert_eq!(t.labels(), ["Save Rule", "Add Seal", "Add Pass", "Cancel"]);
    let footer = t.footer();
    assert_eq!(footer["options"][0]["primary"], true);

    // An earlier card is a step: stage is "step" with the active step named.
    let mut early = apps_thread();
    early.say("xcode");
    assert_eq!(early.node(), "ask_schedule");
    assert_eq!(form(&early)["stage"], "step");

    // Save Rule saves exactly once.
    t.pick(r#"{"action":"footer_pick","node":"review_rule","id":"save_rule"}"#).expect("the pick runs");
    assert_eq!(t.saved().len(), 1);
    assert_eq!(t.payload().unwrap()["outcome"]["icon"], "plus", "{:?}", t.payload());
    assert!(t.say("save rule").is_empty() || t.saved().len() == 1, "a second save adds nothing");
    assert_eq!(t.saved().len(), 1);

    // Cancel saves nothing.
    let mut cancel = apps_thread();
    to_review(&mut cancel);
    cancel.pick(r#"{"action":"footer_pick","node":"review_rule","id":"cancel_rule"}"#).expect("the pick runs");
    assert!(cancel.saved().is_empty(), "cancel saves nothing");
    assert_ne!(cancel.node(), "review_rule");

    // Add Seal and Add Pass save first, then ask their own steps.
    for (id, next) in [("add_seal", "confirm_seal_countdown"), ("add_pass", "ask_pass_kind")] {
        let mut t = apps_thread();
        to_review(&mut t);
        t.pick(&format!(r#"{{"action":"footer_pick","node":"review_rule","id":"{id}"}}"#)).expect("the pick runs");
        assert_eq!(t.saved().len(), 1, "{id} saves the rule first");
        assert_eq!(t.node(), next, "{id}");
    }
}

/// AC-002: "A jump back re-asks one step, keeps the rest and returns to review."
#[test]
fn jump_back_reasks_one_step_and_keeps_the_rest() {
    let mut t = apps_thread();
    to_review(&mut t);
    assert!(!t.rules.exists(), "no rules file exists");
    t.pick(r#"{"action":"footer_pick","node":"rule_form","id":"jump:penalty"}"#).expect("the jump runs");
    assert_eq!(t.node(), "ask_penalty");
    assert_eq!(form(&t)["stage"], "step");
    let kept: Vec<String> = form(&t)["done"].as_array().unwrap().iter().filter_map(|d| d["field"].as_str().map(str::to_string)).collect();
    assert!(kept.contains(&"target".to_string()) && kept.contains(&"schedule".to_string()), "{kept:?}");
    assert!(!kept.contains(&"penalty".to_string()), "{kept:?}");
    t.say("force minimize");
    assert_eq!(t.node(), "review_rule", "back at review after one answer");
    assert!(t.saved().is_empty() && !t.rules.exists(), "nothing was written");
    let done = form(&t)["done"].as_array().unwrap().len();
    assert_eq!(done, 4, "every answer is kept");

    // The name can be asked again too.
    t.pick(r#"{"action":"footer_pick","node":"rule_form","id":"jump:name"}"#).expect("the jump runs");
    assert_eq!(t.node(), "ask_rule_name");
    t.say("Focus Block");
    assert_eq!(t.node(), "review_rule");
    t.pick(r#"{"action":"footer_pick","node":"review_rule","id":"save_rule"}"#).expect("the pick runs");
    let rules = t.saved();
    assert_eq!(rules.len(), 1);
    assert_eq!(rules[0].name, "Focus Block");
    assert!(matches!(rules[0].penalty, Some(leko_core::models::Penalty::ForceMinimize)), "{:?}", rules[0].penalty);
}
