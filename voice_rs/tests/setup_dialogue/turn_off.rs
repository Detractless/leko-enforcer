//! "Turn off YouTube", "Is YouTube blocked?" and "What rules do I have?" answered from the real
//! setup.

use leko_core::models::{Pass, PassCap, PassLength, PassRequirement, Seal};
use leko_core::services::pass_state;
use leko_voice::dialog::actions::PendingQuestion;
use leko_voice::dialog::spec;

use crate::{ends_after, site_rule, start_now, timed, youtube, Thread, COUNTDOWN};

/// AC-003: "turn off youtube answers from the real setup in all three cases"
#[test]
fn turn_off_youtube_answers_from_the_real_setup_in_all_three_cases() {
    // No YouTube rule on: an offer, and a yes starts a YouTube block.
    let mut none = Thread::with(vec![site_rule("rd", "Block Reddit", &["reddit.com"], Seal::NoSeal)]);
    assert_eq!(none.say("Turn off YouTube."), "You have no YouTube rule on. Did you want to block YouTube?");
    assert_eq!(none.saved().len(), 1, "the offer saves nothing");
    assert_eq!(none.say("yes"), spec::node_say("ask_schedule", &[("target", "YouTube")]));
    assert_eq!(none.say("for an hour"), spec::node_say("ask_rule_name", &[("suggested", "YouTube"), ("default", "Rule 001")]));
    none.say("use suggested name");
    assert_eq!(none.say("save rule"), "Blocked YouTube for 1 hour, until 3:42 PM.");
    let made = none.saved().into_iter().find(|r| r.id != "rd").expect("a YouTube block");
    assert_eq!((crate::sites_of(&made), ends_after(&made)), (vec!["youtube.com".to_string()], 3600));

    // An unsealed rule is turned off and the reply names it.
    let mut open = Thread::with(vec![youtube(Seal::NoSeal)]);
    let reply = open.say("Turn off YouTube.");
    assert!(reply.contains("Block YouTube"), "the reply names the rule: {reply}");
    assert!(!open.saved()[0].enabled, "the rule is off");

    // A sealed rule stays on, and the reply names the seal and the exact unlock step.
    let cases = [
        (youtube(COUNTDOWN), "Block YouTube has a countdown seal, so it stays on. Say start unlock for Block YouTube, then wait 10 minutes."),
        (youtube(Seal::RestartSeal), "Block YouTube has a restart seal, so it stays on. Say start unlock for Block YouTube, then restart your Mac."),
        (
            timed(youtube(Seal::ActiveScheduleSeal { buffer_minutes: 0 }), -60, 3600),
            "Block YouTube has an active schedule seal, so it stays on. It opens at 3:42 PM.",
        ),
    ];
    for (rule, want) in cases {
        let mut sealed = Thread::with(vec![rule]);
        let before = std::fs::read(&sealed.rules).unwrap();
        assert_eq!(sealed.say("Turn off YouTube."), want);
        assert_eq!(std::fs::read(&sealed.rules).unwrap(), before, "a sealed rule is left as it was");
    }
    println!("turn off youtube answers from the real setup in all three cases: ok");
}

fn with_pass(mut rule: leko_core::TechnologyManagementRule) -> leko_core::TechnologyManagementRule {
    rule.pass = Pass::EarnPass {
        requirement: PassRequirement::MentalPass,
        length: PassLength::TimedPass { minutes: 15 },
        cap: PassCap::UnlimitedPasses,
    };
    rule
}

/// AC-004: "is youtube blocked tells a full block from a section block"
#[test]
fn is_youtube_blocked_tells_a_full_block_from_a_section_block() {
    let mut off = youtube(Seal::NoSeal);
    off.enabled = false;
    let cases = [
        (vec![youtube(Seal::NoSeal)], "All of YouTube is blocked by Block YouTube."),
        (
            vec![site_rule("shorts", "Block Shorts", &["youtube.com/shorts"], Seal::NoSeal)],
            "Only YouTube Shorts is blocked, by Block Shorts. The rest of YouTube is open.",
        ),
        (vec![off], "Block YouTube covers YouTube, but it is off."),
        (vec![timed(youtube(Seal::NoSeal), 7200, 10800)], "Block YouTube covers YouTube, but its schedule is not active right now."),
        (vec![with_pass(youtube(Seal::NoSeal))], "YouTube is open for 15 more minutes on a pass from Block YouTube."),
        (vec![site_rule("rd", "Block Reddit", &["reddit.com"], Seal::NoSeal)], "Nothing blocks YouTube right now."),
    ];
    for (rules, want) in cases {
        let pass_rule = rules.iter().find(|r| r.pass != Pass::NoPass).cloned();
        let mut thread = Thread::with(rules);
        if let Some(rule) = pass_rule {
            let path = pass_state::state_path(&thread.rules);
            let mut state = pass_state::load(&path).unwrap_or_default();
            pass_state::record(&mut state, &rule, &start_now().moment, "window".into()).unwrap();
            pass_state::save(&path, &state).unwrap();
        }
        assert_eq!(thread.say("Is YouTube blocked?"), want);
    }
    println!("is youtube blocked tells a full block from a section block: ok");
}

/// AC-005: "the rule list reply names real rules and their seals"
#[test]
fn the_rule_list_reply_names_real_rules_and_their_seals() {
    let mut empty = Thread::open();
    assert_eq!(empty.say("What rules do I have?"), spec::node_say("offer_first_rule", &[]));
    assert_eq!(empty.ctx.dialog.frame.pending_question, Some(PendingQuestion::OfferStart));

    let mut off = youtube(Seal::NoSeal);
    off.enabled = false;
    // A rule that is saved but off is counted: the question is what exists, and no new rule is offered.
    let mut none_on = Thread::with(vec![off.clone()]);
    for asked in ["What rules do I have?", "Do you have any rules set up?", "Do I have any rules?"] {
        assert_eq!(none_on.say(asked), "You have 1 rule. You can manage it below, or ask me to make a change.", "{asked}");
        assert_eq!(none_on.ctx.dialog.frame.pending_question, None, "{asked}: nothing is offered");
        let table = none_on.ctx.dialog.frame.payload.as_ref().map(|p| p.to_string()).unwrap_or_default();
        assert!(table.contains("\"enabled\":false"), "{asked}: the table shows the off rule: {table}");
    }
    // "Turn off YouTube" with a YouTube rule that is already off says so and offers no second rule.
    assert_eq!(none_on.say("Turn off YouTube."), "Block YouTube covers YouTube, but it is off.");
    assert_eq!(none_on.saved().len(), 1);

    let rules = vec![
        youtube(COUNTDOWN),
        site_rule("rd", "Block Reddit", &["reddit.com"], Seal::NoSeal),
        site_rule("tt", "Block TikTok", &["tiktok.com"], Seal::NoSeal),
        site_rule("x", "Block X", &["x.com"], Seal::NoSeal),
        site_rule("nf", "Block Netflix", &["netflix.com"], Seal::NoSeal),
        site_rule("off", "Old Facebook rule", &["facebook.com"], Seal::NoSeal),
    ];
    let mut rules = rules;
    rules[5].enabled = false;
    let mut thread = Thread::with(rules);
    let reply = thread.say("What rules do I have?");
    assert_eq!(reply, "You have 6 rules. You can manage them below, or ask me to make a change.");
    let table = thread.ctx.dialog.frame.payload.as_ref().map(|p| p.to_string()).unwrap_or_default();
    assert!(table.contains("\"sealed\":true") && table.contains("\"enabled\":false"), "the table carries the seal and the off rule: {table}");
    assert!(!reply.contains("Facebook"), "an off rule is not listed as on");
    assert!(!reply.contains("Everything looks clear"), "no generic line");
    println!("the rule list reply names real rules and their seals: ok");
}
