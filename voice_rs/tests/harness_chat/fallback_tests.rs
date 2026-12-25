//! When the tool cannot answer, Instant does and says so; and what the decision log keeps.

use serde_json::json;

use crate::lab::{reply, ChatLab, CLAUDE_FAILED};
use crate::scripted_thread::serial;

const OFF: &str = "Turn off YouTube.";

fn rule_on(chat: &ChatLab) -> bool {
    chat.saved()[0].enabled
}

#[test]
fn a_slow_or_failed_tool_falls_back_to_instant_with_the_lead_line() {
    let _lock = serial();
    let mut slow = ChatLab::new();
    slow.lab.toml("enabled = false\nlive_timeout_ms = 700");
    slow.slow(1);
    slow.next(&[reply("Too late.", json!([]))]);
    let said = slow.say(OFF);
    assert!(said.starts_with("Claude took too long, so Instant answered. ") && !said.contains("Too late"), "{said:?}");
    assert!(!rule_on(&slow), "Instant did the change");
    assert_eq!(slow.last_row()["model_fallback"], "timeout");
    // An error code, nothing at all, no JSON from the tool, and a sign-in notice in three forms.
    let notice = "Not logged in. Please run /login";
    let outs = [
        ("", Some(1)),
        ("", None),
        ("not json at all", None),
        (notice, Some(1)),
        (&json!({"result": notice}).to_string(), Some(1)),
        (&json!({"result": notice}).to_string(), None),
    ];
    for (raw, code) in outs {
        let mut chat = ChatLab::new();
        chat.raw_for(1, raw);
        code.iter().for_each(|c| chat.lab.exit_code(*c));
        let said = chat.say(OFF);
        assert!(said.starts_with(CLAUDE_FAILED) && said.len() > CLAUDE_FAILED.len(), "{raw:?}: {said:?}");
        assert!(!said.contains("logged in"), "{said:?}");
        assert!(!rule_on(&chat), "{raw:?}");
        assert_eq!((chat.asks(), chat.last_row()["model_fallback"].as_str()), (1, Some("failed")), "{raw:?}");
    }
    // A tool that is gone cannot be started.
    let mut gone = ChatLab::new();
    std::env::remove_var("LEKO_TEACHER_FAKE_CLI");
    assert!(gone.say(OFF).starts_with(CLAUDE_FAILED));
    assert!(!rule_on(&gone) && gone.asks() == 0);
    // A look-up whose second ask is slow still ends with the app's own line, not with Instant.
    let mut look = ChatLab::new();
    look.lab.toml("enabled = false\nlive_timeout_ms = 700");
    look.slow(2);
    look.next(&[reply("", json!([{"tool": "explain_word", "word": "seal"}]))]);
    let said = look.say("what does seal mean here");
    assert!(said.to_lowercase().contains("seal") && !said.contains("Instant answered"), "{said:?}");
    assert_eq!(look.asks(), 2);
}

#[test]
fn the_log_names_the_model_the_asks_and_the_tools() {
    let _lock = serial();
    let mut chat = ChatLab::new();
    chat.say_to("what do you think of my setup", reply("Looks good.", json!([])));
    let row = chat.last_row();
    assert_eq!((row["engine"].as_str(), row["path"].as_str(), row["asks"].as_u64()), (Some("claude"), Some("harness"), Some(1)), "{row}");
    assert_eq!((&row["tools"], row.get("model_fallback")), (&json!([]), None), "{row}");
    chat.next(&[reply("", json!([{"tool": "explain_word", "word": "seal"}])), reply("It locks a rule.", json!([]))]);
    chat.say("what does seal mean here");
    let row = chat.last_row();
    assert_eq!((row["asks"].as_u64(), &row["tools"]), (Some(2), &json!(["explain_word"])), "{row}");
    let two = json!([{"tool": "turn_rule", "rule": "yt", "on": false}, {"tool": "rename_rule", "rule": "yt", "name": "Clips"}]);
    chat.say_to("off, and call it Clips", reply("", two));
    let row = chat.last_row();
    assert_eq!((row["asks"].as_u64(), &row["tools"]), (Some(1), &json!(["turn_rule", "rename_rule"])), "{row}");
    assert_eq!(row["path"], "harness");
    chat.say_to("what time is it", json!({"nonsense": 1}));
    let row = chat.last_row();
    assert_eq!(row["model_fallback"], "failed", "{row}");
    assert!(row["engine"] != "claude" && row["path"] != "harness", "{row}");
    assert_eq!(chat.lab.log_rows().len(), 4, "one row for every turn");
}
