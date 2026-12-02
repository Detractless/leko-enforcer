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

#[test]
fn wav_roundtrip_and_pill_action_event_cycle_hold_headless() {
    let dir = tempfile::tempdir().expect("tempdir");
    let wav = dir.path().join("test.wav");
    let pcm = vec![0.25_f32, -0.5, 0.75, 0.0];
    leko_voice::audio::write_wav_16k_mono(&wav, &pcm).expect("write wav");
    let (read_pcm, sr) = leko_voice::audio::read_wav_pcm(&wav).expect("read wav");
    assert_eq!(sr, 16_000);
    assert_eq!(read_pcm.len(), pcm.len());
    for (a, b) in pcm.iter().zip(read_pcm.iter()) {
        assert!((a - b).abs() < 1e-3);
    }

    // Verify pill-events.json sequence: listening -> thinking -> speaking -> idle, and error -> idle.
    let events_path = dir.path().join("pill-events.json");
    for ev in [
        event_state("listening", None),
        event_thinking(None),
        event_speaking("Done.", None),
        event_state("error", Some("missing stt")),
        event_state("idle", None),
    ] {
        std::fs::write(&events_path, ev.to_string()).expect("write event");
        let parsed: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&events_path).unwrap()).unwrap();
        assert!(parsed.get("state").is_some());
    }
}
