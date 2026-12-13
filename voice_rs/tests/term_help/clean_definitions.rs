//! A term question gets the plain definition and nothing else, with or without rules.

use leko_voice::dialog::term_help::terms;

use crate::{gossip, reddit_pomodoro, social_pack, youtube_hour, Thread};

/// AC-011: "every term answer is the plain definition with no rule example"
#[test]
fn every_term_answer_is_the_plain_definition_with_no_rule_example() {
    let mut setups = vec![Thread::open(), Thread::with(vec![youtube_hour(), social_pack(), gossip(), reddit_pomodoro()])];
    for thread in &mut setups {
        for id in ["rule", "target", "schedule", "penalty", "pass", "seal"] {
            let term = terms::by_id(id).unwrap();
            for question in [format!("What is a {id}?"), format!("What does {} mean?", term.forms[0])] {
                let reply = thread.say(&question);
                assert_eq!(reply, term.spoken, "{question}");
                assert!(!reply.contains("Your ") && !reply.contains("YouTube") && !reply.contains("Reddit"), "{reply}");
            }
        }
    }
    println!("every term answer is the plain definition with no rule example: ok");
}
