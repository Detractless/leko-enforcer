//! rule-descriptions: a picked model may write a description when the user asks, but its words only
//! wait on the edit card until the user saves. Same stand-in helper as the other turn tests.

use leko_core::models::Seal;
use leko_core::store::description_file;
use serde_json::json;

use crate::lab::{reply, youtube};
use crate::scripted_thread::serial;
use crate::turn_tests::{setup_on_this_mac, Helping};

fn describe(text: &str) -> serde_json::Value {
    json!({"tool": "describe_rule", "rule": "yt", "text": text})
}

/// Review 4: with a model picked, words the user gave are saved as they are (the model's rewrite is
/// never used) and a clear really clears.
#[test]
fn with_a_model_picked_the_users_own_words_and_a_clear_are_kept_as_given() {
    let _lock = serial();
    let (mut chat, _helping): (_, Helping) = setup_on_this_mac(vec![youtube(Seal::NoSeal)]);
    let rules = chat.lab.thread.rules.clone();
    let created = chat.saved()[0].created_at.clone();
    let mine = |rules: &std::path::Path| description_file::load(rules).text_for("yt", &created).map(str::to_string);

    chat.say_to("describe Block YouTube as My own words", reply("Done.", json!([describe("Rewritten by the model")])));
    assert_eq!(mine(&rules).as_deref(), Some("My own words"), "the user's words, not the model's");
    assert_ne!(chat.open_node().as_deref(), Some("edit_card"), "nothing waits on a card");

    chat.say_to("clear the description of Block YouTube", reply("Cleared.", json!([describe("Something new")])));
    assert_eq!(mine(&rules), None, "a clear clears, with a model picked");
}

/// AC-006: "A model's description is shown on the edit card and saved only after the user saves."
#[test]
fn a_description_from_a_model_waits_for_the_users_save() {
    let _lock = serial();
    let (mut chat, _helping): (_, Helping) = setup_on_this_mac(vec![youtube(Seal::NoSeal)]);
    let rules = chat.lab.thread.rules.clone();
    let file = description_file::path_for(&rules);
    let before = chat.bytes();

    let said = chat.say_to("write a description for my video rule", reply("Here it is.", json!([describe("Keeps me off video at work")])));
    assert!(!said.is_empty());
    assert_eq!(chat.open_node().as_deref(), Some("edit_card"), "the words are on the edit card");
    assert!(!file.exists(), "nothing is saved before the user says save");
    assert_eq!(chat.bytes(), before);

    chat.lab.thread.pick(Some("edit_card"), "save_changes").expect("save runs");
    let kept = description_file::load(&rules);
    assert_eq!(kept.entries.len(), 1);
    assert_eq!(kept.entries[0].text, "Keeps me off video at work");
    assert_eq!(chat.bytes(), before, "the rules file keeps its form");

    // A model that was not asked to describe anything changes no description.
    let (mut other, _again): (_, Helping) = setup_on_this_mac(vec![youtube(Seal::NoSeal)]);
    other.say_to("what do you think of it", reply("Fine.", json!([describe("Sneaky words")])));
    assert!(!description_file::path_for(&other.lab.thread.rules).exists());
    assert_ne!(other.open_node().as_deref(), Some("edit_card"));
}
