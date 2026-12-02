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

#[test]
fn live_core_command_execution_pill_config_and_normalization_hold_headless() {
    let dir = tempfile::tempdir().expect("tempdir");
    let rules_path = dir.path().join("rules.json");
    let pill_cfg_path = dir.path().join("pill-config.json");
    let log_path = dir.path().join("decision_log.jsonl");

    // 1. Create, inspect, seal, and delete rules via execute_core_command
    let create_msg = leko_voice::turn_context::execute_core_command(
        "change_state",
        "block reddit.com",
        &rules_path,
        &pill_cfg_path,
    )
    .expect("create rule");
    assert!(create_msg.contains("reddit.com"));
    assert!(rules_path.is_file());

    let inspect_msg = leko_voice::turn_context::execute_core_command(
        "inspect_state",
        "what rules are active",
        &rules_path,
        &pill_cfg_path,
    )
    .expect("inspect rules");
    assert!(inspect_msg.contains("1 active rules"));

    let seal_msg = leko_voice::turn_context::execute_core_command(
        "change_state",
        "seal reddit.com",
        &rules_path,
        &pill_cfg_path,
    )
    .expect("seal rule");
    assert!(seal_msg.contains("Sealed"));

    // Sealed rule cannot be deleted
    let del_sealed = leko_voice::turn_context::execute_core_command(
        "change_state",
        "delete reddit.com",
        &rules_path,
        &pill_cfg_path,
    )
    .expect("delete sealed");
    assert!(del_sealed.contains("No matching unsealed"));

    // 2. Update pill-config.json
    let theme_msg = leko_voice::turn_context::execute_core_command(
        "change_state",
        "switch to light mode",
        &rules_path,
        &pill_cfg_path,
    )
    .expect("theme update");
    assert!(theme_msg.contains("light"));
    let cfg_txt = std::fs::read_to_string(&pill_cfg_path).unwrap();
    assert!(cfg_txt.contains("\"light\""));

    // 3. RMS normalization & fail-open voiceprint when voiceprint.json is absent
    let mut quiet = vec![0.01_f32; 3200];
    leko_voice::audio::normalize_quiet_speech(&mut quiet);
    assert!(quiet[0] > 0.05);
    assert!(leko_voice::ui_bridge::verify_speaker_voiceprint(&quiet, dir.path()));

    // 4. Decision log append
    leko_voice::turn_context::append_decision_log(
        &log_path,
        &serde_json::json!({"outcome":"change_state"}),
    )
    .unwrap();
    assert!(std::fs::read_to_string(&log_path).unwrap().contains("change_state"));
}
