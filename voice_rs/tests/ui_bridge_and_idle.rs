use leko_voice::ui_bridge::{
    consume_block_handoff, event_card_dismiss, event_draft, event_reply_card, event_reset,
    event_speaking, event_state, event_thinking, process_phys_footprint_bytes, rms_to_audio_level,
    sample_pcm_rms_levels,
};

#[test]
fn ui_bridge_events_handoff_and_idle_footprint_match_contract() {
    assert_eq!(event_state("held", None)["state"], "held");
    assert_eq!(event_thinking(Some("block youtube"))["state"], "thinking");
    assert_eq!(event_speaking("Done.", Some(400))["label"], "Maeve Speaking...");
    assert_eq!(event_draft("1", "Focus", "rule", "desc", "raw")["type"], "draft");
    assert_eq!(event_reply_card("hi")["type"], "reply_card");
    assert_eq!(event_reset()["type"], "reset");
    assert_eq!(event_card_dismiss()["type"], "card_dismiss");

    let zero_lvl = rms_to_audio_level(0.0, 0.06);
    assert_eq!(zero_lvl["level"], 0.0);
    let levels = sample_pcm_rms_levels(&vec![0.02; 1600], 16000, 0.06);
    assert_eq!(levels.len(), 3);

    let tmp = tempfile::tempdir().unwrap();
    let handoff = tmp.path().join("block-handoff.json");
    std::fs::write(
        &handoff,
        r#"{"version":1,"event":"block_handoff","domain":"reddit.com","id":"id-1","speech":"reddit.com is blocked."}"#,
    )
    .unwrap();
    let mut last_id = String::new();
    let consumed = consume_block_handoff(&handoff, &mut last_id).expect("consume handoff");
    assert_eq!(consumed["domain"], "reddit.com");
    assert!(!handoff.exists());

    let idle_mb = process_phys_footprint_bytes() as f64 / (1024.0 * 1024.0);
    assert!(idle_mb < 20.0, "expected idle < 20 MB, got {idle_mb:.2}");
}
