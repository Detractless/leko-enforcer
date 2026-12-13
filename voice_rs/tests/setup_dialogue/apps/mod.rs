//! Installed apps from a temporary Applications folder become app rules; a name that is both an
//! app and a website is asked about; an unknown name is never guessed.

use leko_core::models::Target;
use leko_voice::dialog::spec;

use crate::{sites_of, Thread};

const STEAM: (&str, &str) = ("Steam", "com.valvesoftware.steam");
const DISCORD: (&str, &str) = ("Discord", "com.hnc.Discord");

fn apps_of(rule: &leko_core::TechnologyManagementRule) -> Option<Vec<String>> {
    match &rule.target {
        Target::SpecificApps { apps } => Some(apps.clone()),
        _ => None,
    }
}

/// AC-008: "installed apps become app rules and a name clash is asked about"
#[test]
fn installed_apps_become_app_rules_and_a_name_clash_is_asked_about() {
    // An installed app becomes an app rule holding its bundle id.
    let mut steam = Thread::open();
    steam.install(&[STEAM, DISCORD]);
    let reply = steam.say("Block Steam for an hour");
    assert!(reply.starts_with("Blocked the application Steam"), "{reply}");
    let rules = steam.saved();
    assert_eq!(rules.len(), 1);
    assert_eq!(apps_of(&rules[0]), Some(vec![STEAM.1.to_string()]), "the enforcement loop matches bundle ids");

    // An app that is also a known website is asked about, and "both" makes one of each.
    let mut both = Thread::open();
    both.install(&[STEAM, DISCORD]);
    assert_eq!(both.say("Block Discord for an hour"), "The Discord app, the discord.com website, or both?");
    assert!(both.saved().is_empty(), "the question saves nothing");
    let reply = both.say("both");
    assert!(reply.starts_with("Blocked "), "{reply}");
    let rules = both.saved();
    assert_eq!(rules.len(), 2, "one app rule and one website rule: {rules:?}");
    assert!(rules.iter().any(|r| apps_of(r) == Some(vec![DISCORD.1.to_string()])));
    assert!(rules.iter().any(|r| apps_of(r).is_none() && sites_of(r) == vec!["discord.com".to_string()]));

    // "The app" makes only the app rule.
    let mut app_only = Thread::open();
    app_only.install(&[DISCORD]);
    app_only.say("Block Discord for an hour");
    app_only.say("the app");
    let rules = app_only.saved();
    assert_eq!(rules.len(), 1);
    assert_eq!(apps_of(&rules[0]), Some(vec![DISCORD.1.to_string()]));

    // Not installed: the website, with no question.
    let mut web = Thread::open();
    web.install(&[STEAM]);
    let reply = web.say("Block Discord for an hour");
    assert_eq!(reply, "Blocked Discord for 1 hour, until 3:42 PM.");
    assert_eq!(sites_of(&web.saved()[0]), vec!["discord.com".to_string()]);

    // An unknown name is never guessed.
    let mut unknown = Thread::open();
    unknown.install(&[STEAM]);
    let reply = unknown.say("Block Zorblax for an hour");
    assert_eq!(reply, spec::say("errors.unknown_app", &[("name", "Zorblax")]));
    assert!(unknown.saved().is_empty(), "nothing is saved for an unknown name");
    println!("installed apps become app rules and a name clash is asked about: ok");
}
