//! The rule-noun names in voice, and the two handoff events that both apply a rule.

use leko_voice::dialog::{spec, RuleDraft};
use leko_voice::ui_bridge::{consume_block_handoff, handoff_speech};

fn write_handoff(dir: &std::path::Path, event: &str, id: &str, domain: &str) -> std::path::PathBuf {
    let path = dir.join("block-handoff.json");
    let body = serde_json::json!({
        "version": 1, "event": event, "domain": domain, "id": id,
        "speech": format!("{domain} is on."),
    });
    std::fs::write(&path, body.to_string()).unwrap();
    path
}

/// AC-013: "a block handoff and a rule handoff both apply the rule"
#[test]
fn a_block_handoff_and_a_rule_handoff_both_apply_the_rule() {
    let dir = tempfile::tempdir().unwrap();
    let mut last_id = String::new();

    let old = write_handoff(dir.path(), "block_handoff", "id-1", "reddit.com");
    let got = consume_block_handoff(&old, &mut last_id).expect("the block_handoff event is read");
    assert_eq!(got["domain"], "reddit.com");
    assert_eq!(handoff_speech(&got), "reddit.com is on.");
    assert!(!old.exists(), "a read handoff file is removed");

    let new = write_handoff(dir.path(), "rule_handoff", "id-2", "youtube.com");
    let got = consume_block_handoff(&new, &mut last_id).expect("the rule_handoff event is read");
    assert_eq!(got["domain"], "youtube.com");
    assert_eq!(handoff_speech(&got), "youtube.com is on.");

    let again = write_handoff(dir.path(), "rule_handoff", "id-2", "youtube.com");
    assert!(consume_block_handoff(&again, &mut last_id).is_none(), "a repeated id is ignored");
    let other = write_handoff(dir.path(), "something_else", "id-3", "x.com");
    assert!(consume_block_handoff(&other, &mut last_id).is_none(), "an unknown event is ignored");

    let daemon = std::fs::read_to_string(super::repo_file("daemon/src/policy.rs")).unwrap();
    assert!(daemon.contains("\"event\": \"block_handoff\""), "the daemon still sends block_handoff");

    for node in ["confirm_rule", "offer_rule", "focus_rule"] {
        let said = spec::node_say(node, &[("sites", "YouTube"), ("minutes", "30 minutes")]);
        assert!(!said.is_empty() && !said.to_lowercase().contains("unknown"), "{node} is a dialogue node: {said}");
    }
    assert!(RuleDraft::default().sites.is_empty());
    println!("a block handoff and a rule handoff both apply the rule: ok");
}
