//! A good Teacher reply goes live and is served without the CLI; a pattern that would swallow
//! an answer word or an option label is refused.

use leko_voice::dialog::spec;
use leko_voice::playbook::entry::Status;
use leko_voice::teacher::flywheel::learn::{self, Body, Learned};
use leko_voice::teacher::flywheel::pattern_check;

use crate::harness::{Lab, UNSUPPORTED};

pub fn good_reply_goes_live_and_next_time_needs_no_cli_call() {
    let mut lab = Lab::new();
    let id = learn::id_for(UNSUPPORTED);
    let first = lab.say(UNSUPPORTED);
    assert!(first.starts_with("It's "), "{first:?}");
    assert_eq!(lab.calls(), 1);
    let entry = learn::entry(lab.dir(), &id).expect("the reply was learned");
    assert_eq!(entry.status, Status::Live);
    assert_eq!(entry.templates, ["It's {local_time}."]);
    assert!(!entry.hashes.is_empty() && !entry.spec_version.is_empty(), "stamped with the spec it was made under");

    let again = lab.say(UNSUPPORTED);
    assert!(again.starts_with("It's "), "{again:?}");
    assert_eq!(lab.calls(), 1, "the second time needs no CLI call");
    assert_eq!(lab.log_rows().last().unwrap()["playbook_id"], id.as_str(), "the learned entry answered");
    assert!(lab.log_rows().last().unwrap().get("prompt_hash").is_none_or(|h| h.is_null() || h == ""), "no prompt was built");

    // An entry is served with the Teacher off, and a restart keeps it.
    lab.toml("enabled = false");
    leko_voice::teacher::restart(lab.dir());
    assert!(lab.say(UNSUPPORTED).starts_with("It's "));
    assert_eq!(lab.calls(), 1, "still no CLI call with enabled = false");
}

pub fn a_pattern_that_would_swallow_yes_or_an_option_label_is_refused() {
    for word in ["yes", "no", "yeah", "okay", "ok", "sure", "go", "do it", "hello", "thank you", "thanks"] {
        assert!(pattern_check::check(word).is_err(), "{word:?} must be refused");
    }
    // Every answer word and label of every question in the dialogue is refused.
    let mut checked = 0;
    for spec in [spec::current(), spec::default_spec()] {
        for (name, node) in &spec.nodes {
            for option in &node.options {
                for phrase in option.hears.iter().chain(std::iter::once(&option.label)) {
                    assert!(pattern_check::check(phrase).is_err(), "{phrase:?} of {name} must be refused");
                    checked += 1;
                }
            }
        }
    }
    assert!(checked > 20, "the dialogue holds options to check: {checked}");
    // An ordinary request is allowed.
    assert!(pattern_check::check("what is the capital of france").is_ok());

    // The save path refuses too, and writes nothing.
    let lab = Lab::new();
    for word in ["yes", "no", "okay"] {
        let learned = Learned { utterance: word, body: Body::Answer("It's {local_time}.".to_string()), status: Status::Live, priority: false };
        assert!(learn::put(lab.dir(), &learned).is_err(), "{word:?} is not saved");
    }
    assert!(!lab.dir().join("learned_playbook.toml").exists(), "nothing was written");
}
