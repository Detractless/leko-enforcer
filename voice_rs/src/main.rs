use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitCode};
use std::thread;
use std::time::{Duration, Instant};

use leko_voice::audio::MicCapture;
use leko_voice::replies::handle_voice_turn;
use leko_voice::turn_context::TurnContext;
use leko_voice::ui_bridge::{
    consume_block_handoff, default_handoff_path, event_reply_card, event_speaking, event_state,
    event_thinking, process_phys_footprint_bytes,
};
use leko_voice::workers::{GlideWorker, NativeOsTts, SherpaOnnxSttWorker, SttBackend, TtsBackend};
use serde_json::Value;

fn parse_args(args: &[String]) -> Result<bool, String> {
    let mut ui = false;
    for arg in args {
        match arg.as_str() {
            "--help" | "-h" => return Err("usage: leko-voice [--ui]".to_string()),
            "--ui" => ui = true,
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    Ok(ui)
}

fn app_support_dir() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join("Library/Application Support/Leko")
}

fn emit_event(events_path: &Path, event: &Value) {
    if let Some(parent) = events_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let tmp = events_path.with_extension("tmp");
    if fs::write(&tmp, event.to_string()).is_ok() {
        let _ = fs::rename(&tmp, events_path);
    }
}

fn consume_action(actions_path: &Path) -> Option<String> {
    let raw = fs::read_to_string(actions_path).ok()?;
    let _ = fs::remove_file(actions_path);
    let parsed: Value = serde_json::from_str(&raw).ok()?;
    parsed.get("action").and_then(|v| v.as_str()).map(|s| s.to_string())
}

fn ensure_pill_running() -> Option<Child> {
    let already = Command::new("pgrep")
        .args(["-x", "leko-pill"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if already {
        return None;
    }
    let bin = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("leko-pill")))?;
    if bin.is_file() {
        Command::new(bin).spawn().ok()
    } else {
        None
    }
}

fn speak_and_idle(tts: &NativeOsTts, events_path: &Path, text: &str) {
    if text.trim().is_empty() {
        emit_event(events_path, &event_state("idle", None));
        return;
    }
    emit_event(events_path, &event_reply_card(text));
    emit_event(events_path, &event_speaking(text, None));
    let _ = tts.speak_with_levels(text, |lvl| emit_event(events_path, &lvl));
    emit_event(events_path, &event_state("idle", None));
}

struct NoopTts;
impl TtsBackend for NoopTts {
    fn speak(&self, _text: &str) -> Result<(), String> {
        Ok(())
    }
    fn is_loaded(&self) -> bool {
        false
    }
    fn unload(&self) {}
}

fn default_glide_worker() -> std::sync::Arc<GlideWorker> {
    let bin = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("glide-eval-cli")))
        .filter(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from("glide-eval-cli"));
    let ep = app_support_dir().join("glide.sock").to_string_lossy().to_string();
    GlideWorker::new(bin, ep, None, Duration::from_secs(30))
}

fn run_ui_loop() {
    let support = app_support_dir();
    let actions_path = support.join("pill-actions.json");
    let events_path = support.join("pill-events.json");
    let handoff_path = default_handoff_path();

    let mut _pill_child = ensure_pill_running();
    let stt = SherpaOnnxSttWorker::default();
    let tts = NativeOsTts::default();
    let noop_tts = NoopTts;
    let glide = default_glide_worker();
    let mut ctx = TurnContext::default();
    let mut mic: Option<MicCapture> = None;
    let mut last_handoff_id = String::new();
    let mut last_handoff_poll = Instant::now();

    loop {
        if let Some(action) = consume_action(&actions_path) {
            match action.as_str() {
                "ptt_start" => {
                    if let Some(prev) = mic.take() {
                        let _ = prev.stop();
                    }
                    glide.prespawn_on_ptt_start();
                    emit_event(&events_path, &event_state("listening", None));
                    let ep = events_path.clone();
                    match MicCapture::start(move |lvl| emit_event(&ep, &lvl)) {
                        Ok(cap) => mic = Some(cap),
                        Err(e) => {
                            emit_event(&events_path, &event_state("error", Some(&e)));
                            thread::sleep(Duration::from_millis(600));
                            emit_event(&events_path, &event_state("idle", None));
                        }
                    }
                }
                "ptt_cancel" | "stop" => {
                    if let Some(cap) = mic.take() {
                        let _ = cap.stop();
                    }
                    glide.stop();
                    emit_event(&events_path, &event_state("idle", None));
                }
                "ptt_end" => {
                    let pcm = mic.take().map(|c| c.stop()).unwrap_or_default();
                    emit_event(&events_path, &event_thinking(None));
                    if pcm.is_empty() {
                        glide.stop();
                        emit_event(&events_path, &event_state("idle", None));
                        continue;
                    }
                    let initial = match stt.transcribe_primary(&pcm) {
                        Ok(t) => t,
                        Err(e) => {
                            emit_event(&events_path, &event_state("error", Some(&e)));
                            thread::sleep(Duration::from_millis(800));
                            emit_event(&events_path, &event_state("idle", None));
                            glide.stop();
                            stt.unload();
                            continue;
                        }
                    };
                    match handle_voice_turn(&*glide, &stt, &noop_tts, &mut ctx, &pcm, &initial) {
                        Ok(res) => {
                            let reply = res.speech.as_deref().unwrap_or("");
                            speak_and_idle(&tts, &events_path, reply);
                        }
                        Err(e) => {
                            let msg = format!("{e:?}");
                            emit_event(&events_path, &event_state("error", Some(&msg)));
                            thread::sleep(Duration::from_millis(800));
                            emit_event(&events_path, &event_state("idle", None));
                        }
                    }
                    glide.stop();
                    stt.unload();
                }
                _ => {}
            }
        }

        if last_handoff_poll.elapsed() >= Duration::from_millis(200) {
            last_handoff_poll = Instant::now();
            if let Some(handoff) = consume_block_handoff(&handoff_path, &mut last_handoff_id) {
                let text = handoff
                    .get("text")
                    .or_else(|| handoff.get("message"))
                    .or_else(|| handoff.get("reply"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                if !text.is_empty() {
                    speak_and_idle(&tts, &events_path, text);
                }
            }
        }

        thread::sleep(Duration::from_millis(25));
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let ui = match parse_args(&args) {
        Ok(v) => v,
        Err(msg) => {
            eprintln!("{msg}");
            return ExitCode::from(2);
        }
    };
    let rss_mb = process_phys_footprint_bytes() as f64 / (1024.0 * 1024.0);
    println!("{{\"status\":\"ready\",\"ui\":{ui},\"idle_mb\":{rss_mb:.2}}}");
    let _ = std::io::Write::flush(&mut std::io::stdout());
    if ui {
        run_ui_loop();
    }
    ExitCode::SUCCESS
}
