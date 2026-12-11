use leko_core::models::{Seal, Target};
use leko_core::{Clock, Moment};
use leko_voice::custom_rules::handle;
use leko_voice::dialog::spec;

use crate::{assert_plain, custom_rule, pack, pack_on, rules_file, saved, say, LONG_SEAL};

fn utc_now() -> Moment {
    leko_core::io::SystemClock::new("UTC".parse().unwrap()).moment()
}

#[test]
fn voice_turns_packs_on_with_whole_word_names() {
    let (_dir, path) = rules_file(Vec::new());
    for (text, id, spoken) in [
        ("Block social media", "social_media", "social media"),
        ("Enable the gaming pack", "games", "gaming"),
        ("Allow education sites", "education", "education"),
        ("block sports betting", "gambling", "gambling"),
        ("turn on the AI chatbots category", "ai_chatbots", "AI chatbot"),
        ("block music", "music", "music"),
        ("enable work sites", "work", "work"),
    ] {
        let reply = say(text, &path);
        assert_plain(&reply);
        assert_eq!(reply, format!("The {spoken} pack is now on."), "{text}");
        assert!(pack_on(&path, id), "{text} did not turn on {id}");
    }
    let rules = saved(&path);
    assert_eq!(rules.len(), 7, "each pack phrase saves one pack rule: {rules:?}");
    assert!(rules.iter().all(|rule| matches!(rule.target, Target::TopicDetectedWebsites { .. })));

    let settled = std::fs::read(&path).unwrap();
    let reply = say("Block social media", &path);
    assert_eq!(reply, "The social media pack is already on.");
    assert_eq!(std::fs::read(&path).unwrap(), settled, "a repeat changed the file");

    // Everyday words and words inside other words never name a pack.
    let (_fresh_dir, fresh) = rules_file(Vec::new());
    let now = utc_now();
    for text in [
        "i'm working on my homework",
        "block socialmedia.example",
        "turn on email",
        "block news.ycombinator.com",
        "block networking",
        "math homework is due",
    ] {
        assert_eq!(handle(text, &fresh, &now), None, "{text:?} was caught as a pack phrase");
    }
    say("block socialmedia.example", &fresh);
    let rules = saved(&fresh);
    assert!(rules.iter().all(|rule| !rule.id.starts_with("pack-")), "a breaker phrase turned on a pack: {rules:?}");
    assert!(matches!(&rules[0].target, Target::SpecificWebsites { sites } if sites == &vec!["socialmedia.example".to_string()]));
}

#[test]
fn voice_turning_packs_and_custom_rules_off_never_gets_around_a_seal() {
    let queued = Seal::QueuedDelaySeal { delay_seconds: 60, pending_edits: vec![] };
    let (_dir, path) = rules_file(vec![
        pack("social_media", LONG_SEAL),
        pack("games", queued),
        pack("education", Seal::NoSeal),
        custom_rule("sports-streaming", "sports streaming", LONG_SEAL),
        custom_rule("celebrity-gossip", "celebrity gossip", Seal::NoSeal),
        custom_rule("celebrity-news", "celebrity news", Seal::NoSeal),
    ]);
    let before = std::fs::read(&path).unwrap();
    for (text, expected) in [
        ("Turn off the social media pack", "The seal blocks turning off the social media pack."),
        ("remove the social media pack", "The seal blocks removing the social media pack."),
        ("allow social media sites", "The seal blocks turning off the social media pack."),
        ("Remove the sports streaming rule", "The seal blocks removing the sports streaming rule."),
        ("turn off the sports streaming rule", "The seal blocks turning off the sports streaming rule."),
        ("enable email sites", "The seal on the social media pack blocks turning on the email pack."),
        ("Turn off the knitting pack", spec::say("packs.unknown", &[]).as_str()),
        ("remove the custom rule about knitting", "I couldn't find that custom rule, so nothing changed."),
        ("remove the celebrity rule", "2 custom rules match, so nothing changed. Which one: celebrity gossip or celebrity news?"),
    ] {
        let reply = say(text, &path);
        assert_plain(&reply);
        assert_eq!(reply, expected, "{text}");
        assert_eq!(std::fs::read(&path).unwrap(), before, "{text:?} changed the file");
    }

    let reply = say("Turn off the gaming pack", &path);
    assert_eq!(reply, "Queued turning off the gaming pack. It waits for the seal's delay.");
    let games = saved(&path).into_iter().find(|rule| rule.id == "pack-games").unwrap();
    assert!(games.enabled, "a queued turn-off must not land yet");
    let Seal::QueuedDelaySeal { pending_edits, .. } = &games.seal else { panic!("seal changed") };
    assert_eq!((pending_edits[0].key.as_str(), pending_edits[0].value.as_str()), ("enabled", "false"));

    assert_eq!(say("Turn off education", &path), "The education pack is now off.");
    assert!(!pack_on(&path, "education"));
    assert_eq!(say("Remove the celebrity gossip rule", &path), "Removed the celebrity gossip rule.");
    let rules = saved(&path);
    assert!(rules.iter().all(|rule| rule.id != "celebrity-gossip"));
    assert!(rules.iter().any(|rule| rule.id == "celebrity-news"), "a vague or exact name removed the wrong rule");
    assert!(rules.iter().any(|rule| rule.id == "sports-streaming" && rule.enabled && rule.seal == LONG_SEAL));
    assert!(rules.iter().any(|rule| rule.id == "pack-social_media" && rule.enabled && rule.seal == LONG_SEAL));

    for broken in ["{not json", ""] {
        std::fs::write(&path, broken).unwrap();
        for text in ["Turn off the social media pack", "Remove the sports streaming rule", "Block social media"] {
            assert_eq!(say(text, &path), spec::say("errors.unreadable", &[]), "{text}");
            assert_eq!(std::fs::read_to_string(&path).unwrap(), broken, "{text:?} overwrote a broken file");
        }
    }
}

#[test]
fn maeve_turns_nsfw_and_streaming_packs_on_and_off() {
    let (_dir, path) = rules_file(Vec::new());
    for (on_text, off_text, id, spoken) in [
        ("turn on adult content blocking", "turn off adult content blocking", "nsfw", "adult content"),
        ("block streaming", "turn off streaming", "streaming", "streaming"),
    ] {
        assert!(!pack_on(&path, id), "{id} starts off");
        let reply = say(on_text, &path);
        assert_plain(&reply);
        assert_eq!(reply, format!("The {spoken} pack is now on."), "{on_text}");
        assert!(pack_on(&path, id), "{on_text} did not turn on {id}");
        assert_eq!(say(on_text, &path), format!("The {spoken} pack is already on."));
        let reply = say(off_text, &path);
        assert_plain(&reply);
        assert_eq!(reply, format!("The {spoken} pack is now off."), "{off_text}");
        assert!(!pack_on(&path, id));
    }
    assert!(!pack_on(&path, "streaming") && !pack_on(&path, "nsfw"), "no wrong pack was turned on");
    // A custom rule that only mentions streaming is still a custom rule.
    say("block websites about sports streaming", &path);
    assert!(!pack_on(&path, "streaming"));
    assert!(saved(&path).iter().any(|rule| matches!(&rule.target, Target::CustomWebsiteRule { .. })));
}
