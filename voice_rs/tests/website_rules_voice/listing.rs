use leko_core::models::{Seal, Target};
use leko_voice::dialog::spec;

use crate::{ask, assert_plain, custom_rule, pack, rules_file, say, site_rule};

#[test]
fn voice_lists_custom_rules_and_active_packs_briefly() {
    let app = site_rule("rule-1", Target::SpecificApps { apps: vec!["Steam".into()] });
    let site = site_rule("rule-2", Target::SpecificWebsites { sites: vec!["reddit.com".into()] });
    let (_dir, path) = rules_file(vec![app.clone(), site.clone()]);
    let custom = ask("List my custom rules", &path);
    let packs = ask("What policy packs are on?", &path);
    for reply in [&custom, &packs] {
        assert_plain(reply);
    }
    assert_eq!(custom, "You have no Custom Website Rules yet.");
    assert_eq!(packs, "No Topics are on.");
    assert!(!custom.contains("Steam") && !custom.contains("reddit"), "app or site rules listed as custom: {custom}");

    // A custom rule that is saved but off is counted, never called missing.
    let mut saved_off = custom_rule("custom-off", "knitting", Seal::NoSeal);
    saved_off.enabled = false;
    let (_off_dir, off_path) = rules_file(vec![saved_off]);
    assert_eq!(ask("List my custom rules", &off_path), "Custom Website Rules: 1 set up, none on.");

    let mut rules = vec![app, site];
    for (index, topic) in ["sports streaming", "celebrity gossip", "crypto trading tips and tricks", "true crime", "horoscopes", "diet fads", "fan fiction"]
        .iter()
        .enumerate()
    {
        rules.push(custom_rule(&format!("custom-{index}"), topic, Seal::NoSeal));
    }
    let mut off = custom_rule("custom-off", "knitting", Seal::NoSeal);
    off.enabled = false;
    rules.push(off);
    rules.push(pack("social_media", Seal::NoSeal));
    rules.push(pack("games", Seal::NoSeal));
    let mut music = pack("music", Seal::NoSeal);
    music.enabled = false;
    rules.push(music);
    let (_full_dir, full) = rules_file(rules);
    let before = std::fs::read(&full).unwrap();

    let custom = ask("List my custom rules", &full);
    assert_plain(&custom);
    assert_eq!(
        custom,
        "Custom Website Rules: 8 set up. On: sports streaming, celebrity gossip, crypto trading tips, true crime, horoscopes and 2 more."
    );
    assert!(!custom.contains("custom-") && !custom.contains("knitting"), "{custom}");

    let packs = ask("What policy packs are on?", &full);
    assert_plain(&packs);
    assert_eq!(packs, "Topics on: gaming and social media.");
    assert_eq!(say("What policy packs are on?", &full), packs, "a change turn answers the same list");
    assert_eq!(say("list my custom rules", &full), custom);
    assert_eq!(std::fs::read(&full).unwrap(), before, "listing changed the rules file");

    std::fs::write(&full, "{not json").unwrap();
    assert_eq!(ask("What policy packs are on?", &full), spec::say("errors.unreadable", &[]));
    assert_eq!(ask("List my custom rules", &full), spec::say("errors.unreadable", &[]));
    assert_eq!(std::fs::read_to_string(&full).unwrap(), "{not json");
}
