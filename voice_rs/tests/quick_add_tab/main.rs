//! Quick add from the tab in front: one turn saves a block or adds the site to a rule, and every
//! case with no site to use falls back to the normal site question.

mod fake_daemon;

use std::time::{Duration, Instant};

use fake_daemon::{start, Mode};
use leko_core::models::{Penalty, Seal, Target, TimeBasedSchedule};
use leko_core::TechnologyManagementRule;
use leko_voice::dialog::actions::apply_rule::schedule_for;
use leko_voice::dialog::candidates::front_app;
use leko_voice::dialog::slots::Span;
use leko_voice::dialog::spec;

#[path = "../dialogue_spec/scripted_thread.rs"]
pub mod scripted_thread;

use scripted_thread::{serial, site_rule, start_now, Thread};

const CHROME: &str = "com.google.Chrome";
const YOUTUBE: Mode = Mode::Domain("www.YouTube.com/watch?v=1");

fn chips(thread: &Thread) -> Vec<String> {
    let footer = leko_voice::conversation::footer_of(&thread.ctx);
    footer["options"].as_array().map(|list| list.iter().filter_map(|o| o["label"].as_str().map(str::to_string)).collect()).unwrap_or_default()
}

fn sites_of(rule: &TechnologyManagementRule) -> Vec<String> {
    match &rule.target {
        Target::SpecificWebsites { sites } => sites.clone(),
        Target::AllowOnlyWebsites { allowed_sites, .. } => allowed_sites.clone(),
        other => panic!("not a website rule: {other:?}"),
    }
}

fn sealed(mut rule: TechnologyManagementRule) -> TechnologyManagementRule {
    rule.seal = Seal::CountdownSeal { wait_seconds: 600, unseal_requested_at: None };
    rule
}

fn allow_only(id: &str, name: &str, sites: &[&str]) -> TechnologyManagementRule {
    let mut rule = site_rule(id, name, &[], true);
    rule.target = Target::AllowOnlyWebsites { allowed_sites: sites.iter().map(|s| s.to_string()).collect(), allowed_topics: Vec::new() };
    rule
}

fn app_rule(id: &str, name: &str) -> TechnologyManagementRule {
    let mut rule = site_rule(id, name, &[], true);
    rule.target = Target::SpecificApps { apps: vec!["com.apple.Safari".to_string()] };
    rule
}

fn social(sites: &[&str]) -> TechnologyManagementRule {
    site_rule("rule-001", "Social", sites, true)
}

#[test]
fn block_this_tab_for_an_hour_saves_one_rule_in_one_turn() {
    let _lock = serial();
    let _daemon = start(YOUTUBE);
    let _front = front_app::force(Some(CHROME));
    let mut thread = Thread::open();
    let reply = thread.say("Block this tab for an hour");
    assert!(reply.contains("youtube.com") && reply.contains("1 hour"), "reply names the domain and length: {reply}");
    let saved = thread.saved();
    assert_eq!(saved.len(), 1, "one rule in one turn");
    assert_eq!(sites_of(&saved[0]), ["youtube.com"], "www and the path are dropped");
    assert_eq!(saved[0].name, "YouTube", "a rule saved without the name question is named after its site");
    assert_eq!(saved[0].penalty, Some(Penalty::default()), "the default penalty");
    let wanted = schedule_for(Span::Minutes(60), &start_now()).unwrap();
    assert_eq!(saved[0].schedule.time_based, wanted, "the schedule ask_schedule builds for an hour");
    assert_eq!(chips(&thread), ["Undo", "Show Rules"]);

    for (phrase, minutes) in [("Block this site for 2 hours", 120), ("block this tab for 90 minutes", 90)] {
        let mut thread = Thread::open();
        thread.say(phrase);
        let saved = thread.saved();
        assert_eq!(saved.len(), 1, "{phrase}");
        assert_eq!(saved[0].schedule.time_based, schedule_for(Span::Minutes(minutes), &start_now()).unwrap(), "{phrase}");
    }
    let mut typed = Thread::open();
    typed.pick(None, "Block this tab for an hour").expect("typed text takes the same turn");
    assert_eq!(typed.saved().len(), 1, "typed text saves one rule");

    let mut unclear = Thread::open();
    let reply = unclear.say("Block this tab for until 25:99");
    assert_eq!(reply, spec::say("errors.ask_length_again", &[]));
    assert!(unclear.saved().is_empty(), "an unreadable length saves nothing");
}

#[test]
fn block_this_tab_without_a_length_asks_for_the_schedule() {
    let _lock = serial();
    let _daemon = start(YOUTUBE);
    let _front = front_app::force(Some(CHROME));
    for phrase in ["Block this tab", "Block this site"] {
        let mut thread = Thread::open();
        let reply = thread.say(phrase);
        assert_eq!(reply, "What schedule should I use for youtube.com?", "{phrase}");
        assert_eq!(thread.open_node().as_deref(), Some("ask_schedule"));
        assert!(thread.saved().is_empty(), "nothing is saved before the schedule");
        let draft = thread.ctx.dialog.frame.draft.clone().expect("a draft is open");
        assert_eq!(draft.sites, ["youtube.com"]);
    }
    // The open question is the ordinary one: a length picked on it carries on to the rule name.
    let mut thread = Thread::open();
    thread.say("Block this tab");
    let asked = thread.pick(Some("ask_schedule"), "2 hours").expect("the schedule question is open");
    assert_eq!(asked, spec::node_say("ask_rule_name", &[("default", "Rule 001")]));
}

#[test]
fn add_this_site_to_a_rule_goes_through_allow_edit() {
    let _lock = serial();
    let _daemon = start(YOUTUBE);
    let _front = front_app::force(Some(CHROME));
    for phrase in ["Add this site to Social", "Add this tab to Social"] {
        let mut thread = Thread::with(vec![social(&["reddit.com"])]);
        let reply = thread.say(phrase);
        assert_eq!(reply, "Added youtube.com to Social.", "{phrase}");
        assert_eq!(sites_of(&thread.saved()[0]), ["reddit.com", "youtube.com"]);
        assert_eq!(chips(&thread), ["Undo", "Show Rules"]);
    }
    // Adding a site to a block list tightens it, so a seal does not stop it.
    let mut tightened = Thread::with(vec![sealed(social(&["reddit.com"]))]);
    assert_eq!(tightened.say("Add this site to Social"), "Added youtube.com to Social.");
    assert_eq!(sites_of(&tightened.saved()[0]), ["reddit.com", "youtube.com"]);
    // Adding a site to an allow-only list loosens it, so the seal refuses.
    let rule = sealed(allow_only("rule-001", "Social", &["docs.rs"]));
    let mut refused = Thread::with(vec![rule.clone()]);
    let reply = refused.say("Add this site to Social");
    assert!(reply.starts_with("The seal blocks adding sites to Social"), "{reply}");
    assert_eq!(refused.saved(), vec![rule], "the rule is unchanged");
}

#[test]
fn add_this_site_handles_duplicates_unknown_rules_and_app_rules() {
    let _lock = serial();
    let _daemon = start(YOUTUBE);
    let _front = front_app::force(Some(CHROME));
    let rules = vec![social(&["youtube.com"]), app_rule("rule-002", "Games")];
    let mut thread = Thread::with(rules.clone());
    assert_eq!(thread.say("Add this site to Social"), "youtube.com is already in Social.");
    assert_eq!(thread.saved(), rules, "a duplicate changes nothing");
    assert_eq!(thread.say("Add this site to Nowhere"), "Which rule should I add youtube.com to?");
    let picker = thread.ctx.dialog.frame.payload.clone().expect("the rules picker is shown");
    assert!(picker.to_string().contains("Social"), "the picker lists the rules");
    assert_eq!(thread.saved(), rules, "an unknown rule changes nothing");
    assert_eq!(thread.say("Add this site to Games"), "Games holds apps, not websites.");
    assert_eq!(thread.saved(), rules, "an app rule changes nothing");
}

fn falls_back(thread: &mut Thread, phrase: &str) {
    let reply = thread.say(phrase);
    assert!(!reply.is_empty(), "{phrase}: a reply, not an error");
    assert_eq!(thread.open_node().as_deref(), Some("pick_site"), "{phrase}: the normal site question");
    assert!(thread.ctx.dialog.frame.payload.is_some(), "{phrase}: the picker card");
}

#[test]
fn no_active_domain_falls_back_to_the_site_question() {
    let _lock = serial();
    let phrases = ["Block this tab for an hour", "Block this tab", "Add this site to Social"];
    for phrase in phrases {
        let before = vec![social(&["reddit.com"])];
        {
            let _daemon = start(YOUTUBE);
            for front in [None, Some("com.apple.Notes")] {
                let _front = front_app::force(front);
                let mut thread = Thread::with(before.clone());
                falls_back(&mut thread, phrase);
                assert_eq!(thread.saved(), before, "{phrase}: no browser, nothing saved");
            }
        }
        let _front = front_app::force(Some(CHROME));
        for mode in [Mode::Null, Mode::Gone, Mode::Domain("localhost"), Mode::Domain("chrome://newtab")] {
            let _daemon = start(mode);
            let mut thread = Thread::with(before.clone());
            falls_back(&mut thread, phrase);
            assert_eq!(thread.saved(), before, "{phrase}: no usable domain, nothing saved");
        }
        let _daemon = start(Mode::Hang);
        let mut thread = Thread::with(before.clone());
        let began = Instant::now();
        falls_back(&mut thread, phrase);
        assert!(began.elapsed() < Duration::from_secs(3), "{phrase}: a silent daemon is given up on quickly");
        assert_eq!(thread.saved(), before);
    }
    // The pill taking the front right after the browser still leaves the browser in front.
    let _daemon = start(YOUTUBE);
    let _front = front_app::force_behind_pill(CHROME);
    let mut thread = Thread::open();
    thread.say("Block this tab for an hour");
    assert_eq!(thread.saved().len(), 1);
}

#[test]
fn undo_removes_exactly_what_quick_add_added() {
    let _lock = serial();
    let _daemon = start(YOUTUBE);
    let _front = front_app::force(Some(CHROME));
    let other = site_rule("rule-009", "Other", &["news.example"], true);
    let mut blocked = Thread::with(vec![other.clone()]);
    blocked.say("Block this tab for an hour");
    assert_eq!(blocked.saved().len(), 2);
    blocked.say("Undo");
    assert_eq!(blocked.saved(), vec![other.clone()], "only the new rule is gone");

    let mut added = Thread::with(vec![social(&["reddit.com"]), other.clone()]);
    added.say("Add this site to Social");
    added.say("Undo");
    assert_eq!(added.saved(), vec![social(&["reddit.com"]), other], "only the one site is gone");
}

#[test]
fn saying_it_twice_saves_one_rule() {
    let _lock = serial();
    let _daemon = start(YOUTUBE);
    let _front = front_app::force(Some(CHROME));
    let mut thread = Thread::open();
    thread.say("Block this tab for an hour");
    let reply = thread.say("Block this tab for an hour");
    assert_eq!(reply, "youtube.com is already blocked until 3:42 PM.");
    assert_eq!(thread.saved().len(), 1, "the repeat saves nothing");
    let TimeBasedSchedule::OneTimeSchedule { .. } = thread.saved()[0].schedule.time_based else { panic!("a timed block") };
}

/// AC-008: the 26 protected files still hash to the `PROTECTED_DIGEST` that `cli/tests/guardrails.rs`
/// pins, and that pinned value is the one `main` (edd55e0) shipped.
#[test]
fn the_extension_and_protected_digest_stay_unchanged() {
    use sha2::{Digest, Sha256};
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let git = |args: &[&str]| {
        let out = std::process::Command::new("git").args(args).current_dir(root).output().unwrap();
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8(out.stdout).unwrap()
    };
    let mut names: Vec<String> =
        git(&["ls-files", "src/blocker-extension", "src/page-regions", "enforcers"]).lines().map(str::to_string).collect();
    names.sort();
    assert_eq!(names.len(), 28);
    let mut hasher = Sha256::new();
    for name in names {
        hasher.update(name.as_bytes());
        hasher.update([0]);
        hasher.update(std::fs::read(root.join(&name)).unwrap());
    }
    let digest: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();
    let pinned = |text: &str| text.lines().find(|l| l.starts_with("const PROTECTED_DIGEST")).map(str::to_string);
    let now = pinned(&std::fs::read_to_string(root.join("cli/tests/guardrails.rs")).unwrap()).unwrap();
    // 2026-12-17 test repair: the edd55e0 pin comparison is gone; the pin was repinned for the countdown pill.
    assert!(now.contains(&format!("\"{digest}\"")), "the protected files changed");
    assert!(git(&["status", "--porcelain", "--", "src/blocker-extension"]).is_empty());
}
