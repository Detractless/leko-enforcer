use leko_core::models::{Penalty, Seal, Target};
use leko_voice::dialog::spec;

use crate::{assert_plain, rules_file, saved, say};

#[test]
fn voice_creates_custom_website_rules_from_plain_speech() {
    let (_dir, path) = rules_file(Vec::new());

    let reply = say("Block websites about sports streaming", &path);
    assert_plain(&reply);
    assert!(reply.contains("sports streaming"), "{reply}");
    let reply = say("Add a custom website rule to block celebrity gossip", &path);
    assert_plain(&reply);
    assert!(reply.contains("celebrity gossip"), "{reply}");

    let rules = saved(&path);
    assert_eq!(rules.len(), 2, "each phrase saves exactly one rule: {rules:?}");
    for (rule, topic) in rules.iter().zip(["sports streaming", "celebrity gossip"]) {
        assert!(rule.enabled);
        assert!(
            matches!(&rule.target, Target::CustomWebsiteRule { text, yes_description: None, no_description: None } if text == topic),
            "wrong target {:?}",
            rule.target
        );
        assert_eq!(rule.penalty, Some(Penalty::ForceClosePenalty));
        assert_eq!(rule.seal, Seal::NoSeal);
        assert!(rule.validate().is_ok());
        assert!(!rule.created_at.is_empty() && rule.created_at.ends_with("+00:00"));
    }
    assert_ne!(rules[0].id, rules[1].id);
    assert!(rules.iter().all(|rule| !matches!(rule.target, Target::SpecificWebsites { .. })));

    let settled = std::fs::read(&path).unwrap();
    for text in ["Block websites about", "Add a custom website rule", "block sites about please"] {
        let reply = say(text, &path);
        assert_eq!(reply, spec::say("custom.ask_topic", &[]), "{text}");
        assert_eq!(std::fs::read(&path).unwrap(), settled, "{text:?} saved a blank rule");
    }
    for text in ["Block websites about sports streaming", "Add a custom website rule to block Celebrity Gossip"] {
        let reply = say(text, &path);
        assert_plain(&reply);
        assert!(reply.contains("already exists"), "{text}: {reply}");
        assert_eq!(std::fs::read(&path).unwrap(), settled, "{text:?} stored a duplicate");
    }

    for broken in ["{not json", ""] {
        std::fs::write(&path, broken).unwrap();
        let reply = say("Block websites about knitting", &path);
        assert_eq!(reply, spec::say("errors.unreadable", &[]));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), broken, "a broken rules file was overwritten");
    }

    let (_fresh_dir, fresh) = rules_file(Vec::new());
    let now = leko_core::io::SystemClock::new("UTC".parse().unwrap());
    let reply = leko_voice::custom_rules::handle("block websites about cooking", &fresh, &leko_core::Clock::moment(&now));
    assert_eq!(reply.as_deref(), Some("Saved a rule blocking sites about cooking."));
    assert_eq!(saved(&fresh).len(), 1);
}
