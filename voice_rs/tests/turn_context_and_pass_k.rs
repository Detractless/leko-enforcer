use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use leko_voice::spoken_to_written::normalize_written_text;
use leko_voice::turn_context::{
    append_decision_log, build_draft, next_verification_style, should_verify, TurnContext,
};

#[test]
fn pass_k_turn_context_draft_and_verification_hold() {
    assert_eq!(normalize_written_text("block for twenty five minutes"), "block for 25 minutes");

    let now = Instant::now();
    let mut ctx = TurnContext::new(Duration::from_secs(50));
    ctx.note_reply("Okay, what site?", now);
    assert!(!ctx.is_expired(now + Duration::from_secs(45)));
    assert!(ctx.expire_if_needed(now + Duration::from_secs(51)));
    assert!(ctx.last_assistant_reply.is_empty());

    let mut extracted = BTreeMap::new();
    extracted.insert("target".to_string(), "youtube.com".to_string());
    let step = build_draft("block youtube for twenty five minutes", &extracted, true);
    assert_eq!(step.missing, vec!["duration"]);
    assert!(step.ask_seal);

    assert!(!should_verify(true, false, true, true, true, 0.05));
    assert!(!should_verify(false, true, false, false, false, 0.90));
    assert!(should_verify(false, false, true, false, false, 0.90));

    let (s1, _) = next_verification_style(&mut ctx);
    let (s2, _) = next_verification_style(&mut ctx);
    let (s3, _) = next_verification_style(&mut ctx);
    assert_eq!((s1, s2, s3), ("A", "B", "C"));

    let tmp = tempfile::tempdir().unwrap();
    let log_path = tmp.path().join("decision_log.jsonl");
    append_decision_log(&log_path, &serde_json::json!({"utterance":"hi","outcome":"greeting"})).unwrap();
    append_decision_log(&log_path, &serde_json::json!({"utterance":"bye","outcome":"ack"})).unwrap();
    let lines = std::fs::read_to_string(&log_path).unwrap();
    assert_eq!(lines.lines().count(), 2);
}
