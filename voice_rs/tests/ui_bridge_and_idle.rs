use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use leko_voice::ui_bridge::{
    consume_block_handoff, event_card_dismiss, event_draft, event_reply_card, event_reset,
    event_speaking, event_state, event_thinking, handoff_speech, process_phys_footprint_bytes, rms_to_audio_level,
    sample_pcm_rms_levels,
};
use leko_voice::workers::{KrokoSttWorker, SttBackend};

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

    // Verify JSONL stdin protocol compatibility with the native pill (ui/src/native/app.rs):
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
    let stt_prespawn = branch.find("stt.prespawn_on_ptt_start").expect("stt prespawn");
    assert!(mic < stt_prespawn, "mic must open before the stt prespawn");
    assert!(!branch.contains("from_millis(30)"), "no 30 ms delay before capture");

    // The speaker check is gone: no voiceprint step can zero a quiet onset or drop a turn.
    // The recording goes from the quiet speech gain straight to Kroko.
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    assert!(!src.join("isolation").exists() && !src.join("speaker_enrollment").exists(), "the speaker check folders stay removed");
    let replies = include_str!("../src/replies.rs");
    let turn = &replies[replies.find("pub fn run_turn").expect("run_turn")..];
    let gain = turn.find("normalize_quiet_speech(&mut pcm)").expect("the quiet speech gain");
    let kroko = turn.find("transcribe_primary_cancellable(&pcm").expect("the Kroko step");
    let between = &turn[gain..kroko];
    assert!(gain < kroko && !between.contains("TurnResult::Ignored"), "nothing drops a turn between the gain and Kroko");
    for word in ["isolat", "voiceprint", "alkove"] {
        assert!(!replies.contains(word) && !main.contains(word) && !include_str!("../src/ui_bridge.rs").contains(word), "`{word}` is back in the turn path");
    }
}

/// Mock `--stt-worker`: logs each spawn to `<script>.spawns`, waits `ready` s before its ready line,
/// then answers each request with "mock text" after `decode` s. Returns (script, model dir).
fn mock_stt(dir: &Path, ready: &str, decode: &str) -> (PathBuf, PathBuf) {
    let model = dir.join("model");
    fs::create_dir_all(&model).unwrap();
    fs::write(model.join("tokens.txt"), "").unwrap();
    fs::write(model.join("encoder.onnx"), "").unwrap();
    let script = dir.join("mock-stt.sh");
    let body = format!(
        "#!/bin/sh\necho spawn >> \"$0.spawns\"\nsleep {ready}\necho '{{\"ready\":true,\"load_ms\":1,\"version\":\"mock\",\"protocol\":1}}'\nwhile :; do\n  n=$(dd bs=65536 count=1 2>/dev/null | wc -c)\n  [ \"$n\" -gt 0 ] || exit 0\n  sleep {decode}\n  echo '{{\"text\":\"mock text\",\"decode_ms\":1}}'\ndone\n"
    );
    fs::write(&script, body).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    (script, model)
}

fn spawn_count(script: &Path) -> usize {
    fs::read_to_string(format!("{}.spawns", script.display())).map(|s| s.lines().count()).unwrap_or(0)
}

#[test]
fn stt_idle_unload_never_kills_inflight_decode() {
    let tmp = tempfile::tempdir().unwrap();
    let (script, model) = mock_stt(tmp.path(), "0", "0.3");
    let mut stt = KrokoSttWorker::default().with_worker_cmd(script.clone()).with_idle_timeout(Duration::from_millis(50));
    stt.kroko_model_dir = model;
    let stt = Arc::new(stt);
    let done = Arc::new(AtomicBool::new(false));
    let poller = {
        let (stt, done) = (Arc::clone(&stt), Arc::clone(&done));
        thread::spawn(move || {
            let mut unloads = 0;
            while !done.load(Ordering::SeqCst) {
                unloads += usize::from(stt.maybe_unload_if_idle());
                thread::sleep(Duration::from_millis(5));
            }
            unloads
        })
    };
    for _ in 0..2 {
        assert_eq!(stt.transcribe_primary(&[0.1; 160]).expect("decode"), "mock text");
    }
    done.store(true, Ordering::SeqCst);
    assert_eq!(poller.join().unwrap(), 0, "the 50 ms idle gate fired during a 300 ms decode");
    assert_eq!(spawn_count(&script), 1, "the worker was killed and respawned between requests");

    let pid = stt.worker_pid().expect("worker still loaded");
    let t0 = Instant::now();
    while !stt.maybe_unload_if_idle() {
        assert!(t0.elapsed() < Duration::from_secs(3), "idle worker never unloaded");
        thread::sleep(Duration::from_millis(5));
    }
    assert!(!stt.is_loaded());
    assert_eq!(stt.idle_unloads(), 1);
    let ps = std::process::Command::new("ps").args(["-o", "stat=", "-p", &pid.to_string()]).output().unwrap();
    assert!(String::from_utf8_lossy(&ps.stdout).trim().is_empty(), "idle-killed worker {pid} was not reaped");
}

#[test]
fn a_block_handoff_speaks_the_daemon_speech_field() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("block_handoff.json");
    let daemon_payload = serde_json::json!({
        "version": 1,
        "event": "block_handoff",
        "domain": "reddit.com",
        "reason": "rule",
        "speech": "reddit.com is blocked by your Study rule.",
        "at": 1.5,
        "id": "1.500-reddit.com",
    });
    fs::write(&path, daemon_payload.to_string()).unwrap();
    let mut last_id = String::new();
    let handoff = consume_block_handoff(&path, &mut last_id).expect("the daemon handoff is read");
    assert_eq!(handoff_speech(&handoff), "reddit.com is blocked by your Study rule.");

    let first = serde_json::json!({"speech": "From speech.", "text": "From text."});
    assert_eq!(handoff_speech(&first), "From speech.", "speech must be read before text");
    for (key, words) in [("text", "From text."), ("message", "From message."), ("reply", "From reply.")] {
        let older = serde_json::json!({"speech": "  ", key: words});
        assert_eq!(handoff_speech(&older), words, "fallback to {key}");
    }
    assert_eq!(handoff_speech(&serde_json::json!({"speech": 3})), "");
}

#[test]
fn a_fill_turn_sends_a_transcript_skips_the_ai_and_ends_idle_while_ptt_end_still_sends() {
    use leko_voice::ui_bridge::event_transcript;
    assert_eq!(event_transcript("open it"), serde_json::json!({"type": "transcript", "text": "open it"}));
    // The pill reads the stop word as given, so the fill word reaches the main loop untouched.
    use leko_voice::conversation::footer::pill_lines::action_of;
    assert_eq!(action_of(r#"{"action":"ptt_fill"}"#).as_deref(), Some("ptt_fill"));
    assert_eq!(action_of(r#"{"action":"ptt_end"}"#).as_deref(), Some("ptt_end"));
    // A fill turn answers with the words, then rests. The AI call sits after that early return.
    let turn = include_str!("../src/replies.rs");
    let fill = turn.find("if req.fill {").expect("the fill branch");
    let ai = turn.find("handle_voice_turn_cancellable(req.glide").expect("the AI call");
    let think = turn.find("TurnSignal::Thinking { turn_id, query: query.clone() }").expect("the thinking bubble");
    assert!(fill < think && think < ai, "a fill turn must return before the thinking bubble and the AI");
    let branch = &turn[fill..think];
    assert!(branch.contains("TurnSignal::Transcript") && branch.contains("return TurnResult::Ignored"), "{branch}");
    // Both stop words run the same turn; only the fill word sets the flag, and idle follows an ignored turn.
    let main = include_str!("../src/main.rs");
    assert!(main.contains("\"ptt_fill\" | \"ptt_end\" =>") && main.contains("fill: action == \"ptt_fill\""));
    assert!(main.contains("TurnResult::Ignored => emit_event(&sink, &event_state(\"idle\", None))"));
}
