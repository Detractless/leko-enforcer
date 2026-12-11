//! The spoken length parser and the ask again path.

use crate::scripted_router::Thread;
use crate::thread_with_draft;
use leko_voice::dialog::spec;
use leko_voice::dialog::spoken_length::{parse_length, say_minutes, Length};

/// "spoken lengths are read and unknown lengths are asked again"
#[test]
fn spoken_lengths_are_read_and_unknown_lengths_are_asked_again() {
    for (said, minutes) in [
        ("two hours", 120),
        ("for two hours", 120),
        ("3 hours", 180),
        ("90 minutes", 90),
        ("an hour and a half", 90),
        ("half an hour", 30),
        ("an hour", 60),
        ("one and a half hours", 90),
        ("two and a half hours", 150),
        ("forty five minutes", 45),
        ("1 hour", 60),
        ("make it 3 hours", 180),
    ] {
        assert_eq!(parse_length(said), Length::Minutes(minutes), "{said}");
    }
    for said in ["for a while", "a few hours", "a couple of hours", "forever", "three days", "0 minutes", "100 hours", "banana hours", "until tonight"] {
        assert_eq!(parse_length(said), Length::Unclear, "{said} is never guessed");
    }
    for said in ["YouTube Shorts", "add Reddit too", ""] {
        assert_eq!(parse_length(said), Length::Absent, "{said}");
    }
    assert_eq!((say_minutes(120), say_minutes(90), say_minutes(30), say_minutes(60)), ("2 hours".into(), "1 hour and 30 minutes".into(), "30 minutes".into(), "1 hour".into()));

    // In a thread, an unreadable length asks again and changes nothing.
    let mut thread = thread_with_draft();
    assert_eq!(thread.say("make it for a while"), spec::say("errors.ask_length_again", &[]));
    assert_eq!(thread.draft().minutes, Some(120), "the old length is kept, nothing is guessed");
    let mut fresh = Thread::open();
    fresh.say("I want to block something");
    assert_eq!(fresh.say("YouTube Shorts for a few hours"), spec::say("errors.ask_length_again", &[]));
    assert_eq!(fresh.draft().minutes, None, "an unclear length never becomes a default block");
    assert!(!fresh.rules.exists());

    // A length with no draft and no history creates nothing.
    let mut lone = Thread::open();
    lone.say("make it three hours");
    assert!(lone.ctx.dialog.frame.draft.is_none() && !lone.rules.exists());
    println!("spoken lengths are read and unknown lengths are asked again: ok");
}
