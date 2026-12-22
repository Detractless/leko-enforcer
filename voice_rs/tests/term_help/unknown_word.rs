//! "What is X?" for an installed app gives its local status; an unknown word never opens the menu.

use leko_voice::dialog::spec;
use leko_voice::dialog::term_help::explain;

use crate::{rule, Thread};
use leko_core::models::Target;

/// AC-015: "what is an app gives its local status and an unknown word never gets the menu"
#[test]
fn what_is_an_app_gives_its_local_status_and_an_unknown_word_never_gets_the_menu() {
    let mut thread = Thread::open();
    thread.install("FluidVoice", "com.fluid.voice");
    thread.install("Vivaldi", "com.vivaldi.Vivaldi");
    let mut covered = rule("r1", "Vivaldi", Target::SpecificApps { apps: vec!["com.vivaldi.Vivaldi".into()] });
    covered.enabled = true;
    leko_core::store::atomic::save(&thread.rules, &leko_core::store::native_json::NativeStore { version: 1, rules: vec![covered] }).unwrap();

    for question in ["What is FluidVoice?", "What does FluidVoice do?"] {
        let reply = thread.say_raw(question);
        assert!(reply.starts_with("FluidVoice is an app on this Mac."), "{reply}");
        assert!(reply.contains(&spec::say("terms.app_not_running", &[])), "{reply}");
        assert!(reply.contains(&spec::say("terms.app_not_covered", &[])), "{reply}");
        assert!(!reply.contains("I do not know what apps do."), "{reply}");
        assert!(reply.contains("block FluidVoice for an hour"), "{reply}");
    }
    let covered_reply = thread.say_raw("What is Vivaldi?");
    assert!(covered_reply.contains(&spec::say("terms.app_covered", &[])), "{covered_reply}");

    // A rule that holds the app but is off is named as off, and no new rule is offered.
    let mut off = rule("r1", "Vivaldi", Target::SpecificApps { apps: vec!["com.vivaldi.Vivaldi".into()] });
    off.enabled = false;
    leko_core::store::atomic::save(&thread.rules, &leko_core::store::native_json::NativeStore { version: 1, rules: vec![off] }).unwrap();
    let off_reply = thread.say_raw("What is Vivaldi?");
    assert!(off_reply.ends_with("A rule covers it, but that rule is off."), "{off_reply}");
    assert!(!off_reply.contains("No rule covers it") && !off_reply.contains("block Vivaldi for an hour"), "{off_reply}");

    let menu = spec::say("terms.menu", &[]);
    for question in ["What is flux?", "What does glimmer do?"] {
        let reply = thread.say_raw(question);
        assert!(!reply.is_empty() && reply != menu, "{question}: {reply}");
        assert!(!reply.contains(&menu) && !reply.contains("Which one?"), "{question}: {reply}");
        assert!(!reply.contains("is an app on this Mac"), "{reply}");
        assert!(explain::is_unknown_subject(&question.to_lowercase().replace('?', ""), &[]), "{question}");
    }
    // With no subject at all, the menu still opens (checked in term_menu.rs and topic_switch.rs).
    assert_eq!(explain::subject("explain a word for me please"), None);
    println!("what is an app gives its local status and an unknown word never gets the menu: ok");
}
