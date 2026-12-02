use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, ExitCode, Stdio};
use std::sync::{Arc, Mutex};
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

type PillSink = Arc<Mutex<Option<ChildStdin>>>;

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

fn emit_event(sink: &PillSink, event: &Value) {
    let Ok(mut guard) = sink.lock() else {
        return;
    };
    let Some(stdin) = guard.as_mut() else {
        return;
    };
    let line = format!("{}\n", event);
    if stdin.write_all(line.as_bytes()).is_err() || stdin.flush().is_err() {
        *guard = None;
    }
}

fn consume_action(actions_path: &Path) -> Option<String> {
    let raw = fs::read_to_string(actions_path).ok()?;
    let _ = fs::remove_file(actions_path);
    let parsed: Value = serde_json::from_str(&raw).ok()?;
    parsed.get("action").and_then(|v| v.as_str()).map(|s| s.to_string())
}

fn spawn_pill_with_stdin() -> Option<(Child, ChildStdin)> {
    let _ = Command::new("pkill").args(["-x", "leko-pill"]).status();
    thread::sleep(Duration::from_millis(80));
    let bin = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("leko-pill")))?;
    if !bin.is_file() {
        return None;
    }
    let mut child = Command::new(bin).stdin(Stdio::piped()).spawn().ok()?;
    let stdin = child.stdin.take()?;
    Some((child, stdin))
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

fn default_glide_worker() -> Arc<GlideWorker> {
    let bin = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("glide-eval-cli")))
        .filter(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from("glide-eval-cli"));
    let ep = std::env::var("LEKO_GLIDE_EP").unwrap_or_else(|_| "cpu".to_string());
    let warm = app_support_dir().join("models/glide-0.4b-onnx/model_int8.onnx");
    GlideWorker::new(bin, ep, warm.is_file().then_some(warm), Duration::from_secs(30))
}

fn speak_and_idle(tts: &NativeOsTts, sink: &PillSink, text: &str) {
    if text.trim().is_empty() {
        emit_event(sink, &event_state("idle", None));
        return;
    }
    let _ = tts.speak_with_ready_and_levels(
        text,
        |duration_ms| {
            emit_event(sink, &event_reply_card(text));
            emit_event(sink, &event_speaking(text, (duration_ms > 0).then_some(duration_ms)));
        },
        |lvl| emit_event(sink, &lvl),
    );
    emit_event(sink, &event_state("idle", None));
}

fn run_ui_loop() {
    let support = app_support_dir();
    let actions_path = support.join("pill-actions.json");
    let handoff_path = default_handoff_path();

    let (mut pill_child, pill_stdin) = match spawn_pill_with_stdin() {
        Some((c, s)) => (Some(c), Some(s)),
        None => (None, None),
    };
    let sink: PillSink = Arc::new(Mutex::new(pill_stdin));

    let stt = SherpaOnnxSttWorker::default();
    let tts = NativeOsTts::default();
    let noop_tts = NoopTts;
    let glide = default_glide_worker();
    let mut ctx = TurnContext::default();
    let mut mic: Option<MicCapture> = None;
    let mut last_handoff_id = String::new();
    let mut last_handoff_poll = Instant::now();

    loop {
        if let Some(ref mut child) = pill_child {
            if child.try_wait().ok().flatten().is_some() {
                if let Some((c, s)) = spawn_pill_with_stdin() {
                    *child = c;
                    if let Ok(mut g) = sink.lock() {
                        *g = Some(s);
                    }
                }
            }
        }

        if let Some(action) = consume_action(&actions_path) {
            match action.as_str() {
                "ptt_start" => {
                    if let Some(prev) = mic.take() {
                        let _ = prev.stop();
                    }
                    glide.prespawn_on_ptt_start();
                    emit_event(&sink, &event_state("listening", None));
                    let sink_c = Arc::clone(&sink);
                    match MicCapture::start(move |lvl| emit_event(&sink_c, &lvl)) {
                        Ok(cap) => mic = Some(cap),
                        Err(e) => {
                            eprintln!("[leko-voice] mic error: {e}");
                            emit_event(&sink, &event_state("error", Some(&e)));
                            thread::sleep(Duration::from_millis(600));
                            emit_event(&sink, &event_state("idle", None));
                        }
                    }
                }
                "ptt_cancel" | "stop" => {
                    if let Some(cap) = mic.take() {
                        let _ = cap.stop();
                    }
                    glide.stop();
                    emit_event(&sink, &event_state("idle", None));
                }
                "ptt_end" => {
                    let pcm = mic.take().map(|c| c.stop()).unwrap_or_default();
                    emit_event(&sink, &event_thinking(None));
                    if pcm.is_empty() {
                        glide.stop();
                        emit_event(&sink, &event_state("idle", None));
                        continue;
                    }
                    let initial = match stt.transcribe_primary(&pcm) {
                        Ok(t) => t,
                        Err(e) => {
                            eprintln!("[leko-voice] mic error: {e}");
                            emit_event(&sink, &event_state("error", Some(&e)));
                            thread::sleep(Duration::from_millis(800));
                            emit_event(&sink, &event_state("idle", None));
                            glide.stop();
                            stt.unload();
                            continue;
                        }
                    };
                    if !initial.trim().is_empty() {
                        emit_event(&sink, &event_thinking(Some(&initial)));
                    }
                    match handle_voice_turn(&*glide, &stt, &noop_tts, &mut ctx, &pcm, &initial) {
                        Ok(res) => {
                            let reply = res.speech.as_deref().unwrap_or("");
                            speak_and_idle(&tts, &sink, reply);
                        }
                        Err(e) => {
                            let msg = format!("{e:?}");
                            eprintln!("[leko-voice] turn error: {msg}");
                            emit_event(&sink, &event_state("error", Some(&msg)));
                            thread::sleep(Duration::from_millis(800));
                            emit_event(&sink, &event_state("idle", None));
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
                    speak_and_idle(&tts, &sink, text);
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
