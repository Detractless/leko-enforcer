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

    // Verify JSONL stdin protocol compatibility with ui/src/main.rs and ui/src/web/pill.js:
    // 1. audio_level: { type: "audio_level", level: number }
    let lvl = rms_to_audio_level(0.03, 0.06);
    assert_eq!(lvl["type"], "audio_level");
    assert!(lvl["level"].is_f64());

    // 2. listening -> thinking (with query) -> reply_card -> speaking (with text, label, duration_ms) -> idle
    let events = [
        event_state("listening", None),
        event_thinking(Some("Hello, is anyone there?")),
        event_reply_card("Hi, I'm here."),
        event_speaking("Hi, I'm here.", Some(1200)),
        event_state("error", Some("missing stt")),
        event_state("idle", None),
    ];
    let jsonl: String = events.iter().map(|e| format!("{e}\n")).collect();
    let lines: Vec<serde_json::Value> = jsonl
        .lines()
        .map(|l| serde_json::from_str(l).expect("valid jsonl"))
        .collect();
    assert_eq!(lines[0]["state"], "listening");
    assert_eq!(lines[1]["state"], "thinking");
    assert_eq!(lines[1]["query"], "Hello, is anyone there?");
    assert_eq!(lines[2]["type"], "reply_card");
    assert_eq!(lines[2]["text"], "Hi, I'm here.");
    assert_eq!(lines[3]["state"], "speaking");
    assert_eq!(lines[3]["text"], "Hi, I'm here.");
    assert_eq!(lines[3]["label"], "Maeve Speaking...");
    assert_eq!(lines[3]["duration_ms"], 1200);
    assert_eq!(lines[4]["state"], "error");
    assert_eq!(lines[5]["state"], "idle");
}

#[test]
fn ptt_start_opens_mic_first_and_voiceprint_keeps_quiet_onsets() {
    let main = include_str!("../src/main.rs");
    let start = main.find("\"ptt_start\" =>").expect("ptt_start branch");
    let end = main.find("\"ptt_cancel\" | \"stop\" =>").expect("stop branch");
    let branch = &main[start..end];
    let mic = branch.find("MicCapture::start").expect("mic start");
    let prespawn = branch.find("prespawn_on_ptt_start").expect("glide prespawn");
    assert!(mic < prespawn, "mic must open before glide prespawn");
    assert!(!branch.contains("from_millis(30)"), "no 30 ms delay before capture");

    let bridge = include_str!("../src/ui_bridge.rs");
    assert!(!bridge.contains("0.15 * ci"), "relative gate must not zero quiet onsets");
    assert!(bridge.contains("if co < 0.003"), "absolute frame gate retained");
}
