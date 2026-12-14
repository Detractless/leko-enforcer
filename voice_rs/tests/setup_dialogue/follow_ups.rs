//! Follow ups on the rule this thread made last: seal that, delete, make it longer or shorter,
//! add or remove a site, and undo, each through the seal check.

use leko_core::models::Seal;
use leko_voice::dialog::spec;

use crate::{ends_after, save_rules, site_rule, sites_of, youtube, Thread, COUNTDOWN};

const SEAL_ASK: &str = "Seal the block on YouTube until 3:42 PM? You won't be able to turn it off or delete it before then.";

/// AC-014: "seal that asks first and names what is at stake"
#[test]
fn seal_that_asks_first_and_names_what_is_at_stake() {
    let mut timed = Thread::open();
    timed.say("Block YouTube for 1 hour");
    assert_eq!(timed.say("Seal that"), SEAL_ASK);
    assert_eq!(timed.saved()[0].seal, Seal::NoSeal, "asking seals nothing");
    assert_eq!(timed.say("yes"), "Sealed YouTube until 3:42 PM.");
    assert_eq!(timed.saved()[0].seal, Seal::ActiveScheduleSeal { buffer_minutes: 0 });

    let mut declined = Thread::open();
    declined.say("Block YouTube for 1 hour");
    declined.say("Seal that");
    assert!(spec::default_spec().lists["general.cancel"].contains(&declined.say("no")));
    assert_eq!(declined.saved()[0].seal, Seal::NoSeal, "no leaves it unsealed");

    let mut always = Thread::with(vec![site_rule("rd", "Block Reddit", &["reddit.com"], Seal::NoSeal)]);
    assert_eq!(
        always.say("Seal Reddit"),
        "Seal the block on Reddit with a 10 minute countdown seal? Turning it off would then take a 10 minute wait."
    );
    assert_eq!(always.say("yes"), "Sealed Block Reddit with a 10 minute countdown seal.");
    assert_eq!(always.saved()[0].seal, Seal::CountdownSeal { wait_seconds: 600, unseal_requested_at: None });

    let mut nothing = Thread::open();
    assert_eq!(nothing.say("Seal that"), spec::say("seal.nothing_to_seal", &[]));
    assert!(nothing.saved().is_empty());
    println!("seal that asks first and names what is at stake: ok");
}

/// AC-015: "delete asks first and a sealed rule is kept"
#[test]
fn delete_asks_first_and_a_sealed_rule_is_kept() {
    let mut open = Thread::with(vec![youtube(Seal::NoSeal)]);
    assert_eq!(open.say("Delete the YouTube rule"), "Delete the rule for YouTube? YouTube will be open again right away.");
    assert!(spec::default_spec().lists["general.cancel"].contains(&open.say("no")));
    assert_eq!(open.saved().len(), 1, "no keeps it");
    open.say("Delete the YouTube rule");
    open.say("yes");
    assert!(open.saved().is_empty(), "yes deletes it");

    let mut sealed = Thread::with(vec![youtube(COUNTDOWN)]);
    let before = std::fs::read(&sealed.rules).unwrap();
    assert_eq!(
        sealed.say("Delete the YouTube rule"),
        "Block YouTube has a countdown seal, so I kept it. Say start unlock for Block YouTube, then wait 10 minutes."
    );
    assert_eq!(sealed.ctx.dialog.frame.pending_question, None, "nothing waits for a yes");
    assert_eq!(std::fs::read(&sealed.rules).unwrap(), before);
    println!("delete asks first and a sealed rule is kept: ok");
}

/// AC-016: "make it three hours and add reddit too change the last rule through the seal check"
#[test]
fn make_it_three_hours_and_add_reddit_too_change_the_last_rule_through_the_seal_check() {
    let mut thread = Thread::open();
    thread.say("Block YouTube for 1 hour");
    assert_eq!(thread.say("Make it 3 hours"), "Done. Blocking YouTube for 3 hours.");
    assert_eq!(thread.say("Add Reddit too"), "Done. Blocking YouTube and Reddit for 3 hours.");
    let rules = thread.saved();
    assert_eq!(rules.len(), 1, "follow ups change the first rule, never make a second");
    assert_eq!((sites_of(&rules[0]), ends_after(&rules[0])), (vec!["youtube.com".to_string(), "reddit.com".to_string()], 10800));

    // Loosening an unsealed rule applies.
    thread.say("Make it 2 hours");
    thread.say("Remove Reddit");
    let rules = thread.saved();
    assert_eq!((sites_of(&rules[0]), ends_after(&rules[0])), (vec!["youtube.com".to_string()], 7200));

    // On a sealed rule, loosening is refused with the unlock step and tightening applies.
    thread.say("Add Reddit too");
    thread.say("Seal that");
    thread.say("yes");
    let sealed = std::fs::read(&thread.rules).unwrap();
    let shorter = thread.say("Make it 1 hour");
    assert!(shorter.starts_with("The seal blocks") && shorter.ends_with("It opens at 4:42 PM."), "{shorter}");
    let fewer = thread.say("Remove Reddit");
    assert!(fewer.starts_with("The seal blocks"), "{fewer}");
    assert_eq!(std::fs::read(&thread.rules).unwrap(), sealed, "refused follow ups change nothing");
    thread.say("Add TikTok too");
    let rules = thread.saved();
    assert_eq!(rules.len(), 1);
    assert_eq!(sites_of(&rules[0]), vec!["youtube.com".to_string(), "reddit.com".to_string(), "tiktok.com".to_string()]);
    assert_eq!(ends_after(&rules[0]), 7200);
    println!("make it three hours and add reddit too change the last rule through the seal check: ok");
}

/// AC-017: "undo that restores the earlier state and respects seals"
#[test]
fn undo_that_restores_the_earlier_state_and_respects_seals() {
    let mut fresh = Thread::open();
    assert_eq!(fresh.say("Undo that"), spec::say("undo.nothing", &[]));

    let mut created = Thread::open();
    created.say("Block YouTube for 1 hour");
    assert_eq!(created.say("Undo that"), "Undone. I removed YouTube.");
    assert!(created.saved().is_empty());
    assert_eq!(created.say("Undo that"), spec::say("undo.nothing", &[]), "undo works once per change");

    let mut edited = Thread::open();
    edited.say("Block YouTube for 1 hour");
    edited.say("Make it 3 hours");
    assert_eq!(edited.say("Undo that"), "Undone. YouTube is back as it was.");
    assert_eq!(ends_after(&edited.saved()[0]), 3600);

    let mut deleted = Thread::with(vec![youtube(Seal::NoSeal)]);
    deleted.say("Delete the YouTube rule");
    deleted.say("yes");
    assert!(deleted.saved().is_empty());
    deleted.say("Undo that");
    assert_eq!(deleted.saved(), vec![youtube(Seal::NoSeal)], "the deleted rule is back as saved");

    // Only inside the thread that made the change.
    let mut maker = Thread::open();
    maker.say("Block YouTube for 1 hour");
    let mut other = Thread::sharing(&maker);
    assert_eq!(other.say("Undo that"), spec::say("undo.nothing", &[]));
    assert_eq!(maker.saved().len(), 1);

    // A change made in the app in between is never wiped.
    let mut rules = maker.saved();
    rules[0].name = "Renamed in the app".into();
    save_rules(&maker.rules, rules.clone());
    assert_eq!(maker.say("Undo that"), spec::say("undo.changed_since", &[]));
    assert_eq!(maker.saved(), rules);

    // Undo is no back door around a seal.
    let mut sealed = Thread::open();
    sealed.say("Block YouTube for 1 hour");
    sealed.say("Seal that");
    sealed.say("yes");
    let before = std::fs::read(&sealed.rules).unwrap();
    assert_eq!(sealed.say("Undo that"), "YouTube has an active schedule seal, so I can't undo that yet. It opens at 3:42 PM.");
    assert_eq!(std::fs::read(&sealed.rules).unwrap(), before);
    println!("undo that restores the earlier state and respects seals: ok");
}
