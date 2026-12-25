//! Real turns through a stand-in for the helper program: an added model is asked like the other
//! tools, the harness keeps every rule it has, and a model that fails is named in one line.

use std::path::Path;

use leko_voice::model_choice::add_model::{use_helper, Helper};
use serde_json::json;

use crate::lab::{countdown, reply, youtube, ChatLab};
use crate::scripted_thread::serial;
use leko_core::models::Seal;

const OFF: &str = "Turn off YouTube.";
const FAILED: &str = "My model did not answer, so Instant answered.";

/// Gives the helper back to the real one when a test ends.
struct Helping;
impl Drop for Helping {
    fn drop(&mut self) {
        use_helper(None);
    }
}

/// The stand-in helper: ask N is kept in `stdin.N` with its words in `argv`, and answered with `reply.N`.
fn script(rec: &Path) -> String {
    let r = rec.display();
    format!(
        "#!/bin/sh\necho x >> \"{r}/calls\"\nn=$(($(wc -l < \"{r}/calls\")))\nprintf '%s\\n' \"$@\" > \"{r}/argv\"\ncat > \"{r}/stdin.$n\"\n\
         cat \"{r}/reply.$n\" 2>/dev/null\n[ -f \"{r}/code\" ] && exit \"$(cat \"{r}/code\")\"\nexit 0\n"
    )
}

/// A lab with these rules, one added model "My model" in the list and that model picked.
fn setup(rules: Vec<leko_core::TechnologyManagementRule>) -> (ChatLab, Helping) {
    let chat = ChatLab::with(rules);
    std::fs::write(&chat.lab.fake, script(&chat.lab.rec)).unwrap();
    let list = json!({"version": 1, "models": [{"id": "own-fake", "name": "My model", "kind": "key", "service": "openai", "model": "gpt-4o"}]});
    std::fs::write(chat.lab.support.join("added-models.json"), list.to_string()).unwrap();
    use_helper(Some(Helper { exe: chat.lab.fake.clone(), extra: Vec::new() }));
    chat.choose("own-fake");
    (chat, Helping)
}

#[test]
fn an_added_model_talks_and_a_sealed_rule_stays_sealed() {
    let _lock = serial();
    let (mut chat, _helping) = setup(vec![youtube(Seal::NoSeal)]);
    let said = chat.say_to("what do you think of it", reply("Looks good to me.", json!([])));
    assert_eq!(said, "Looks good to me.");
    assert_eq!(chat.asks(), 1);
    let words: Vec<String> = chat.lab.recorded("argv").lines().map(str::to_string).collect();
    assert_eq!(words, vec!["ask".to_string(), "own-fake".into(), "--support-dir".into(), chat.lab.support.display().to_string()], "the helper gets the id and the folder, never a key");
    assert!(chat.prompt(1).contains("what do you think of it"), "the message is on the helper's input");
    assert_eq!(chat.last_row()["engine"], "own-fake");
    assert_eq!(chat.last_row()["path"], "harness");

    // A model that asks for what a seal forbids changes nothing, and the answer is the app's own.
    let forbidden = [
        json!({"tool": "turn_rule", "rule": "yt", "on": false}),
        json!({"tool": "delete_rule", "rule": "yt"}),
        json!({"tool": "set_schedule", "rule": "yt", "minutes": 1}),
    ];
    for call in forbidden {
        let (mut sealed, _helping) = setup(vec![youtube(countdown())]);
        let before = sealed.bytes();
        let said = sealed.say_to("lift it now", reply("Banana, it is off.", json!([call.clone()])));
        assert!(said.to_lowercase().contains("seal") && !said.contains("Banana"), "{call}: {said:?}");
        assert_eq!(sealed.bytes(), before, "{call}: the rules file is the same byte for byte");
        sealed.say("yes");
        assert_eq!(sealed.bytes(), before, "{call}: still the same after a yes");
    }
}

#[test]
fn a_failed_added_model_is_named_and_instant_answers() {
    let _lock = serial();
    for (raw, code) in [("", Some(1)), ("", None), ("not json at all", None)] {
        let (mut chat, _helping) = setup(vec![youtube(Seal::NoSeal)]);
        chat.raw_for(1, raw);
        code.iter().for_each(|c| chat.lab.exit_code(*c));
        let said = chat.say(OFF);
        assert!(said.starts_with(FAILED) && said.len() > FAILED.len(), "{raw:?}: {said:?}");
        assert!(!chat.saved()[0].enabled, "{raw:?}: Instant did the change");
        assert_eq!((chat.asks(), chat.last_row()["model_fallback"].as_str()), (1, Some("failed")), "{raw:?}");
    }
    // A helper that is gone cannot be started: the same line, and nothing was run.
    let (mut chat, _helping) = setup(vec![youtube(Seal::NoSeal)]);
    std::env::remove_var("LEKO_TEACHER_FAKE_CLI");
    use_helper(Some(Helper { exe: "/no/such/helper".into(), extra: Vec::new() }));
    let said = chat.say(OFF);
    assert!(said.starts_with(FAILED), "{said:?}");
    assert!(!chat.saved()[0].enabled && chat.asks() == 0);
}
