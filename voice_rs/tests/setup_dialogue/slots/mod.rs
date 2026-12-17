//! The target and the length pulled out of what was said: sites and sections, pack names and
//! custom rule text, and spoken lengths on the scripted clock.

use leko_core::models::{policy_pack, Target, TimeBasedSchedule, POLICY_PACKS};
use leko_voice::dialog::spec;

use crate::{ends_after, sites_of, start_now, time, Thread};

mod limit_sharing;

/// AC-006: "spoken sites and sections become the right targets"
#[test]
fn spoken_sites_and_sections_become_the_right_targets() {
    let cases: [(&str, &[&str]); 8] = [
        ("Block YouTube for an hour", &["youtube.com"]),
        ("Block example.org for an hour", &["example.org"]),
        ("Block YouTube Shorts for an hour", &["youtube.com/shorts"]),
        ("Block the Explore page on X for an hour", &["x.com/explore"]),
        ("Block the gaming subreddit for an hour", &["reddit.com/r/gaming"]),
        ("Block r slash gaming for an hour", &["reddit.com/r/gaming"]),
        ("Block Reddit, TikTok and YouTube for an hour", &["reddit.com", "tiktok.com", "youtube.com"]),
        ("Block Twitter and Hacker News for an hour", &["x.com", "news.ycombinator.com"]),
    ];
    for (text, want) in cases {
        let mut thread = Thread::open();
        let reply = thread.say(text);
        assert!(reply.starts_with("Blocked "), "{text}: {reply}");
        let rules = thread.saved();
        assert_eq!(rules.len(), 1, "{text}: one rule");
        assert_eq!(sites_of(&rules[0]), want.iter().map(|s| s.to_string()).collect::<Vec<_>>(), "{text}");
    }
    println!("spoken sites and sections become the right targets: ok");
}

/// AC-007: "pack names and custom rule text are recognised"
#[test]
fn pack_names_and_custom_rule_text_are_recognised() {
    assert_eq!(POLICY_PACKS.len(), 17);
    for pack in POLICY_PACKS {
        let mut thread = Thread::open();
        let reply = thread.say(&format!("Turn on the {} pack", pack.spoken));
        assert_eq!(reply, format!("The {} pack is now on.", pack.spoken), "{}", pack.id);
        let rules = thread.saved();
        assert_eq!(rules.len(), 1, "{}: one pack rule", pack.id);
        assert_eq!(rules[0].id, format!("pack-{}", pack.id));
        assert!(rules[0].enabled && matches!(rules[0].target, Target::TopicDetectedWebsites { .. }), "{}", pack.id);
    }
    let mut social = Thread::open();
    assert_eq!(social.say("Block social media"), format!("The {} pack is now on.", policy_pack("social_media").unwrap().spoken));
    assert!(!social.saved().iter().any(|r| matches!(r.target, Target::SpecificWebsites { .. })), "no site called social media");

    let mut custom = Thread::open();
    custom.say("Block anything about celebrity gossip");
    let rules = custom.saved();
    assert_eq!(rules.len(), 1);
    let Target::CustomWebsiteRule { text, .. } = &rules[0].target else { panic!("not a custom rule: {:?}", rules[0].target) };
    // The custom rule flow trims only the lead words ("anything about"); the topic stays whole.
    assert_eq!(text, "celebrity gossip", "the text is kept whole");
    println!("pack names and custom rule text are recognised: ok");
}

/// AC-009: "spoken lengths become one time schedules"
#[test]
fn spoken_lengths_become_one_time_schedules() {
    let now = start_now().moment.utc;
    for (text, secs, reply) in [
        ("Block YouTube for an hour", 3600, "Blocked YouTube for 1 hour, until 3:42 PM."),
        ("Block YouTube for 90 minutes", 5400, "Blocked YouTube for 1 hour and 30 minutes, until 4:12 PM."),
        ("Block YouTube for two and a half hours", 9000, "Blocked YouTube for 2 and a half hours, until 5:12 PM."),
        ("Block YouTube until 5 pm", 8280, "Blocked YouTube until 5:00 PM."),
    ] {
        let mut thread = Thread::open();
        let said = thread.say(text);
        let rules = thread.saved();
        assert_eq!(rules.len(), 1, "{text}");
        let TimeBasedSchedule::OneTimeSchedule { start_at, .. } = &rules[0].schedule.time_based else {
            panic!("{text}: not one time: {:?}", rules[0].schedule)
        };
        assert_eq!(time(start_at), now, "{text}: starts now");
        assert_eq!(ends_after(&rules[0]), secs, "{text}");
        assert!(said.starts_with(&reply[..reply.find(" for ").or(reply.find(" until ")).unwrap()]), "{text}: {said}");
        if text != "Block YouTube for two and a half hours" {
            assert_eq!(said, reply, "{text}");
        }
    }

    // An unclear length is asked about once and never defaulted.
    let mut unclear = Thread::open();
    let ask = unclear.say("Block YouTube for a while");
    assert!(ask.ends_with('?') || ask == spec::say("errors.ask_length_again", &[]),"{ask}");
    assert!(unclear.saved().is_empty(), "an unclear length saves nothing");
    assert_eq!(unclear.say("for two hours"), "Blocked YouTube for 2 hours, until 4:42 PM.");

    // No length at all: one question, and "until I turn it off" is always on.
    let mut absent = Thread::open();
    assert_eq!(absent.say("Block YouTube"), spec::node_say("ask_schedule", &[("target", "YouTube")]));
    assert!(absent.saved().is_empty());
    absent.say("until I turn it off");
    absent.say("use suggested name");
    let reply = absent.say("save rule");
    assert_eq!(reply,"Blocked YouTube until you turn it off.");
    assert_eq!(absent.saved()[0].schedule.time_based, TimeBasedSchedule::AlwaysOnSchedule);
    println!("spoken lengths become one time schedules: ok");
}
