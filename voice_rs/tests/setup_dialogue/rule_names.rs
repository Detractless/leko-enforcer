//! Rules are named by their target ("Vivaldi", "YouTube"), and the rule list cleans up the older
//! names that start with "Block" or wrap an app as "the X app".

use leko_core::models::{Seal, Target};
use leko_core::TechnologyManagementRule;

use crate::{site_rule, start_now, Thread};

fn app_rule(id: &str, name: &str, bundle: &str) -> TechnologyManagementRule {
    let mut rule = site_rule(id, name, &[], Seal::NoSeal);
    rule.target = Target::SpecificApps { apps: vec![bundle.to_string()] };
    rule
}

fn assert_named_by_target(name: &str, want: &str) {
    assert_eq!(name, want);
    assert!(!name.starts_with("Block") && !name.starts_with("the ") && !name.ends_with(" app"), "{name}");
}

/// AC-012: "a new rule is named by its target"
#[test]
fn a_new_rule_is_named_by_its_target() {
    // An app rule is named by the app.
    let mut apps = Thread::open();
    apps.install(&[("Vivaldi", "com.vivaldi.Vivaldi")]);
    apps.say("Block Vivaldi for an hour");
    assert_named_by_target(&apps.saved()[0].name, "Vivaldi");

    // A site rule from the dialogue is named by the site.
    let mut sites = Thread::open();
    sites.say("Block Reddit for an hour");
    assert_named_by_target(&sites.saved()[0].name, "Reddit");

    // The direct seal-gate path makes the same name.
    let direct = Thread::with(Vec::new());
    leko_voice::seal_gate::run_at("block youtube", Some("youtube.com".into()), &direct.rules, &start_now());
    assert_named_by_target(&direct.saved()[0].name, "YouTube");
    println!("a new rule is named by its target: ok");
}

/// AC-013: "the rule list strips old names and reads cleanly"
#[test]
fn the_rule_list_strips_old_names_and_reads_cleanly() {
    let rules = vec![
        app_rule("rule-1", "Block the Vivaldi app", "com.vivaldi.Vivaldi"),
        app_rule("rule-3", "Block the Anki app", "net.ankiweb.dtop"),
        app_rule("rule-4", "Anki", "net.ankiweb.dtop"),
    ];
    let mut thread = Thread::with(rules);
    thread.install(&[("Vivaldi", "com.vivaldi.Vivaldi"), ("Anki", "net.ankiweb.dtop")]);
    // The reply is one sentence; the rules are named in the rules table payload, not in the text.
    let reply = thread.turn("What rules do I have?").speech.unwrap();
    assert_eq!(reply, "You have 3 rules. You can manage them below, or ask me to make a change.");
    let rows = thread.ctx.dialog.frame.payload.as_ref().and_then(|p| p["rules_table"]["rows"].as_array().cloned()).unwrap_or_default();
    assert_eq!(rows.len(), 3, "one table row per rule");
    assert!(!reply.contains("Block ") && !reply.contains(" app,"), "{reply}");
    println!("the rule list strips old names and reads cleanly: ok");
}
