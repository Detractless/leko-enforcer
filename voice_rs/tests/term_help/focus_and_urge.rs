//! Practical focus help is a concrete Yes or No offer built from the setup, and a craving for a
//! blocked site gets one calm line with no way out.

use leko_core::models::{Target, TimeBasedSchedule};
use leko_voice::dialog::actions::PendingQuestion;
use leko_voice::dialog::spec;

use crate::{at, sites, youtube_hour, Thread};

fn sites_of(rule: &leko_core::TechnologyManagementRule) -> Vec<String> {
    match &rule.target {
        Target::SpecificWebsites { sites } => sites.clone(),
        other => panic!("not a website rule: {other:?}"),
    }
}

fn one_hour(rule: &leko_core::TechnologyManagementRule) -> bool {
    rule.schedule.time_based == TimeBasedSchedule::OneTimeSchedule { start_at: at(0), end_at: at(3600) }
}

/// AC-005: "focus help offers a concrete action from the setup"
#[test]
fn focus_help_offers_a_concrete_action_from_the_setup() {
    // No rules: two named common sites for an hour, as a waiting question that yes carries out.
    for text in ["Can you help me focus?", "I keep getting distracted"] {
        let mut empty = Thread::open();
        let offer = empty.say(text);
        assert_eq!(offer, spec::node_say("focus_rule", &[("sites", "YouTube and Reddit")]), "{text}");
        let sites_wanted = vec!["youtube.com".to_string(), "reddit.com".to_string()];
        assert_eq!(empty.ctx.dialog.frame.pending_question, Some(PendingQuestion::FocusBlock { sites: sites_wanted.clone() }));
        assert!(empty.saved().is_empty(), "the offer saves nothing");
        assert_eq!(empty.say("yes"), "Blocked YouTube and Reddit for 1 hour, until 3:42 PM.");
        let rules = empty.saved();
        assert_eq!(rules.len(), 1);
        assert!(sites_of(&rules[0]) == sites_wanted && one_hour(&rules[0]), "{rules:?}");
    }

    // A rule that is off: offered back on for an hour by name.
    let mut off = sites("rd", "Block Reddit", &["reddit.com"]);
    off.enabled = false;
    let mut thread = Thread::with(vec![off.clone()]);
    assert_eq!(thread.say("Can you help me focus?"), "Block Reddit is off. Want me to turn it on for an hour so you can focus?");
    assert_eq!(thread.ctx.dialog.frame.pending_question, Some(PendingQuestion::TurnOnFor { rule_id: "rd".into() }));
    assert_eq!(thread.say("yes"), "Block Reddit is on for 1 hour, until 3:42 PM.");
    let rules = thread.saved();
    assert!(rules[0].enabled && one_hour(&rules[0]), "{rules:?}");

    // No keeps everything as it was.
    let mut declined = Thread::with(vec![off.clone()]);
    declined.say("I keep getting distracted");
    assert!(spec::default_spec().lists["general.cancel"].contains(&declined.say("no")));
    assert_eq!(declined.saved(), vec![off]);

    // Sites already blocked are skipped.
    let mut some = Thread::with(vec![sites("yt", "Block YouTube", &["youtube.com"])]);
    assert_eq!(some.say("Can you help me focus?"), "Want me to block Reddit and X for an hour so you can focus?");

    // A craving for a site nothing blocks is an offer too.
    let mut free = Thread::open();
    assert_eq!(free.say("I want to watch YouTube"), "Nothing blocks YouTube right now. Want me to block it for an hour?");
    assert_eq!(free.say("yes"), "Blocked YouTube for 1 hour, until 3:42 PM.");
    assert_eq!(sites_of(&free.saved()[0]), vec!["youtube.com".to_string()]);

    let said = thread.said.lock().unwrap().clone();
    assert!(said.iter().all(|line| !line.contains("Take a breath") && *line != spec::say("general.coaching", &[])), "{said:?}");
    println!("focus help offers a concrete action from the setup: ok");
}

/// AC-006: "a craving on a blocked site gets the calm reply and no way out"
#[test]
fn a_craving_on_a_blocked_site_gets_the_calm_reply_and_no_way_out() {
    let mut timed = Thread::with(vec![youtube_hour()]);
    let before = std::fs::read(&timed.rules).unwrap();
    let reply = timed.say("I really want to watch YouTube right now");
    assert_eq!(
        reply,
        "That pull is real, and it fades if you ride it out. YouTube stays blocked by Block YouTube for 60 more minutes, until 3:42 PM."
    );
    timed.clock.advance(1500);
    let later = timed.say("I'm dying to check YouTube");
    assert!(later.ends_with("for 35 more minutes, until 3:42 PM."), "{later}");

    let mut always = Thread::with(vec![sites("yt", "Block YouTube", &["youtube.com"])]);
    let calm = always.say("I'm so tempted to watch YouTube");
    assert_eq!(calm, "That pull is real, and it fades if you ride it out. YouTube stays blocked by Block YouTube.");

    for (thread, line) in [(&timed, &reply), (&always, &calm)] {
        assert_eq!(thread.ctx.dialog.frame.pending_question, None, "no way out waits for a yes");
        let lower = line.to_lowercase();
        for banned in ["turn off", "turn it off", "pass", "shorten", "unblock", "unlock", "pause"] {
            assert!(!lower.contains(banned), "{banned:?} in {line}");
        }
    }
    assert_eq!(std::fs::read(&timed.rules).unwrap(), before, "the rule is unchanged");
    println!("a craving on a blocked site gets the calm reply and no way out: ok");
}
