use std::{fs, thread};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, ExitCode, Stdio};
use std::sync::{atomic::{AtomicBool, Ordering}, mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use leko_voice::audio::MicCapture;
use leko_voice::isolation::stream_feed::{self, HoldFeed};
use leko_voice::replies::{TurnResult, TurnSignal};
use leko_voice::conversation::footer::{line::is_footer_line, pill_lines, turn as footer_turn};
use leko_voice::conversation::pill_actions::{end_without_reply, open_hold, show_muted_reply, silence, silent_reply, Silence};
use leko_voice::conversation::Conversation;
use leko_voice::ui_bridge::{
    consume_block_handoff, default_handoff_path, event_card_dismiss, event_reply_card,
    event_reset, event_speaking, event_state, event_thinking, event_transcript, handoff_speech,
    process_phys_footprint_bytes, TurnRequest, TurnRunner,
};
use leko_voice::workers::{GlideWorker, NativeOsTts, KrokoSttWorker};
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

fn unix_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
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

fn consume_action_file(actions_path: &Path) -> Option<String> {
    let raw = fs::read_to_string(actions_path).ok()?;
    let _ = fs::remove_file(actions_path);
    let parsed: Value = serde_json::from_str(&raw).ok()?;
    parsed.get("action").and_then(|v| v.as_str()).map(|s| s.to_string())
}

fn spawn_pill_piped(tx: mpsc::Sender<String>) -> Option<(Child, ChildStdin)> {
    let _ = Command::new("pkill").args(["-x", "leko-pill"]).status();
    thread::sleep(Duration::from_millis(80));
    let bin = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("leko-pill")))?;
    if !bin.is_file() {
        return None;
    }
    let mut child = Command::new(bin)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    let stdin = child.stdin.take()?;
    if let Some(stdout) = child.stdout.take() {
        thread::spawn(move || pill_lines::forward(stdout, tx));
    }
    Some((child, stdin))
}

fn default_glide_worker() -> Arc<GlideWorker> {
    let bin = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("glide-eval-cli")))
        .filter(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from("glide-eval-cli"));
    let ep = std::env::var("LEKO_GLIDE_EP").unwrap_or_else(|_| {
        if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
            "metal"
        } else {
            "cpu"
        }
        .to_string()
    });
    let ep_kind = leko_glide::ExecutionProvider::parse(&ep).unwrap_or(leko_glide::ExecutionProvider::Cpu);
    let dir = leko_glide::resolve_model_dir(None).unwrap_or_else(|_| app_support_dir().join("models/glide-0.4b-msi"));
    let warm = leko_glide::model_file_to_open(&dir, ep_kind);
    let idle_secs: u64 = std::env::var("LEKO_GLIDE_IDLE_UNLOAD_SECONDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(300);
    GlideWorker::new(bin, ep, warm.is_file().then_some(warm), Duration::from_secs(idle_secs))
}

fn spawn_speech(
    tts: &Arc<NativeOsTts>,
    sink: &PillSink,
    speech_cancel: &mut Arc<AtomicBool>,
    text: String,
) {
    if text.trim().is_empty() {
        silent_reply(&mut |e| emit_event(sink, &e)); // an in-place card leaves the speech running
        return;
    }
    speech_cancel.store(true, Ordering::SeqCst);
    let cancel = Arc::new(AtomicBool::new(false));
    *speech_cancel = Arc::clone(&cancel);
    let tts = Arc::clone(tts);
    let sink = Arc::clone(sink);
    thread::spawn(move || {
        let _ = tts.speak_with_ready_and_levels(
            &text,
            Some(&cancel),
            |duration_ms| {
                if !cancel.load(Ordering::Relaxed) {
                    emit_event(&sink, &event_reply_card(&text));
                    emit_event(&sink, &event_speaking(&text, (duration_ms > 0).then_some(duration_ms)));
                }
            },
            |lvl| emit_event(&sink, &lvl),
        );
        if !cancel.load(Ordering::Relaxed) {
            emit_event(&sink, &event_state("idle", None));
        }
    });
}

fn run_ui_loop() {
    let support = app_support_dir();
    let actions_path = support.join("pill-actions.json");
    let rules_path = leko_voice::custom_rules::shared_rules_path();
    let pill_config_path = support.join("pill-config.json");
    let decision_log_path = support.join("decision_log.jsonl");
    let handoff_path = default_handoff_path();
    let (act_tx, act_rx) = mpsc::channel::<String>();

    let (mut pill_child, pill_stdin) = match spawn_pill_piped(act_tx.clone()) {
        Some((c, s)) => (Some(c), Some(s)),
        None => (None, None),
    };
    let sink: PillSink = Arc::new(Mutex::new(pill_stdin));

    let stt = Arc::new(KrokoSttWorker::default());
    let isolation = leko_voice::isolation::worker_client::client();
    let tts = Arc::new(NativeOsTts::default());
    let mut runner = TurnRunner::new();
    let glide = default_glide_worker();
    glide.trigger_warm();
    let mut conv = Conversation::launched(&pill_config_path);
    // Looks for the tools; a saved choice whose tool is gone goes back to Instant.
    leko_voice::model_choice::model_tools::start(&pill_config_path);
    let mut mic: Option<MicCapture> = None;
    let mut hold_feed: Option<HoldFeed> = None;
    let mut turn_tag = None;
    let mut speech_cancel = Arc::new(AtomicBool::new(false));
    let mut last_handoff_id = String::new();
    let mut last_handoff_poll = Instant::now();
    let guard_events_path = leko_core::enforcement::browser_guard::guard_files::events_path(&leko_core::store::default_pill_config_dir());
    let mut guard_events = leko_voice::browser_guard_voice::EventPoller::new(&guard_events_path, unix_ms());
    let mut last_guard_poll = Instant::now();

    loop {
        if let Some(ref mut child) = pill_child {
            if child.try_wait().ok().flatten().is_some() {
                if let Some((c, s)) = spawn_pill_piped(act_tx.clone()) {
                    *child = c;
                    if let Ok(mut g) = sink.lock() {
                        *g = Some(s);
                    }
                }
            }
        }

        let action = act_rx
            .try_recv()
            .ok()
            .or_else(|| consume_action_file(&actions_path));
        if let Some(action) = action {
            let _ = fs::remove_file(&actions_path);
            match action.as_str() {
                "ptt_start" => {
                    runner.cancel();
                    speech_cancel.store(true, Ordering::SeqCst);
                    leko_voice::bluetooth_output::live().press_check();
                    if let Some(prev) = mic.take() {
                        let _ = prev.stop();
                    }
                    let sink_c = Arc::clone(&sink);
                    let open_mic = || { let m = MicCapture::start(move |lvl| emit_event(&sink_c, &lvl)); leko_voice::bluetooth_output::live().press_tone(); m };
                    mic = open_hold(open_mic, &mut |e| emit_event(&sink, &e), |m| {
                        glide.prespawn_on_ptt_start();
                        stt.prespawn_on_ptt_start();
                        isolation.prespawn_on_ptt_start(&support);
                        hold_feed = m.and_then(|m| stream_feed::start(isolation, m.buffer(), &support));
                    });
                }
                "ptt_cancel" | "stop" => {
                    silence(Silence::Stop, &mut conv, &mut runner, &speech_cancel, leko_voice::bluetooth_output::live());
                    hold_feed = None;
                    if let Some(cap) = mic.take() {
                        let _ = cap.stop();
                    }
                    emit_event(&sink, &event_card_dismiss());
                    emit_event(&sink, &event_reset());
                    emit_event(&sink, &event_state("idle", None));
                }
                "ptt_fill" | "ptt_end" => {
                    leko_voice::bluetooth_output::live().release();
                    let pcm = mic.take().map(|c| c.stop()).unwrap_or_default();
                    let feed = hold_feed.take();
                    let peak = pcm.iter().fold(0.0_f32, |m, &s| m.max(s.abs()));
                    eprintln!("[leko-voice] ptt_end samples={} peak={peak:.4}", pcm.len());
                    if pcm.len() < 2400 {
                        eprintln!("[leko-voice] short tap ({} samples < 2400); ignoring", pcm.len());
                        leko_voice::bluetooth_output::live().settle();
                        emit_event(&sink, &event_state("idle", None));
                        continue;
                    }
                    runner.start(TurnRequest {
                        support_dir: support.clone(), rules_path: rules_path.clone(),
                        pill_config_path: pill_config_path.clone(), decision_log_path: decision_log_path.clone(),
                        stt: Arc::clone(&stt), glide: Arc::clone(&glide), ctx: conv.context().clone(), pcm,
                        isolation_feed: Mutex::new(feed), fill: action == "ptt_fill",
                    });
                    turn_tag = Some(conv.begin_turn(runner.last_started_id()));
                }
                "hush" | "thread_end" => {
                    let kind = if action == "hush" { Silence::Hush } else { Silence::ThreadEnd };
                    silence(kind, &mut conv, &mut runner, &speech_cancel, leko_voice::bluetooth_output::live());
                    hold_feed = None;
                    if let Some(cap) = mic.take() {
                        let _ = cap.stop();
                    }
                }
                // The mute words and the model words (`model_instant`, `model_claude`, ...) from the bar:
                // one call that sets and saves the choice, so this loop gains no logic.
                word if leko_voice::model_choice::is_word(word) => {
                    leko_voice::model_choice::apply(word, &mut conv, &pill_config_path, &speech_cancel, (&mut runner, &sink, &mut pill_child));
                }
                line if is_footer_line(line) => {
                    // A click or typed answer in the footer: a plain user turn, like speech.
                    if !footer_turn::quiet_pick(line) { speech_cancel.store(true, Ordering::SeqCst); }
                    let paths = [rules_path.as_path(), pill_config_path.as_path(), decision_log_path.as_path()];
                    turn_tag = footer_turn::start(&mut runner, &mut conv, line, paths, &glide).or(turn_tag);
                    eprintln!("[leko-voice] footer answer handled");
                }
                _ => {}
            }
        }

        while let Some(signal) = runner.poll() {
            if !runner.is_current(signal.turn_id()) || !conv.accepts(signal.turn_id()) { continue; }
            match signal {
                TurnSignal::Thinking { query, .. } => emit_event(&sink, &event_thinking(Some(&query))),
                TurnSignal::Transcript { text, .. } => emit_event(&sink, &event_transcript(&text)),
                TurnSignal::ModelsNeeded { .. } => emit_event(&sink, &leko_voice::ui_bridge::event_models_needed()),
                TurnSignal::Done { result, .. } => {
                    glide.set_turn_cancel(None);
                    let tag = turn_tag.take().filter(|t| conv.accepts_tag(*t));
                    let (ms, hold_open) = (runner.turn_ms(), mic.is_some());
                    match result {
                        TurnResult::Completed { speech, ctx: fresh } => {
                            if !tag.is_some_and(|t| conv.complete(t, fresh)) {
                                end_without_reply("stale reply", ms, hold_open, &mut |e| emit_event(&sink, &e));
                                continue;
                            }
                            let text = speech.unwrap_or_default();
                            if conv.muted() {
                                show_muted_reply(ms, text, &mut speech_cancel, { let sink = Arc::clone(&sink); move |e| emit_event(&sink, &e) });
                            } else {
                                spawn_speech(&tts, &sink, &mut speech_cancel, text);
                            }
                        }
                        TurnResult::Ignored => emit_event(&sink, &event_state("idle", None)),
                        TurnResult::Error(msg) => {
                            eprintln!("[leko-voice] turn error turn_ms={ms}: {msg}");
                            emit_event(&sink, &event_state("error", Some(&msg)));
                        }
                        TurnResult::Cancelled => end_without_reply("cancelled", ms, hold_open, &mut |e| emit_event(&sink, &e)),
                    }
                }
            }
        }

        if last_handoff_poll.elapsed() >= Duration::from_millis(200) {
            last_handoff_poll = Instant::now();
            if let Some(handoff) = consume_block_handoff(&handoff_path, &mut last_handoff_id) {
                let text = handoff_speech(&handoff);
                if !text.is_empty() {
                    spawn_speech(&tts, &sink, &mut speech_cancel, text);
                }
            }
        }

        let mut guard_lines = Vec::new();
        if last_guard_poll.elapsed() >= Duration::from_millis(200) {
            last_guard_poll = Instant::now();
            guard_lines = guard_events.poll();
        }
        if !guard_lines.is_empty() {
            spawn_speech(&tts, &sink, &mut speech_cancel, guard_lines.join(" "));
        }

        glide.maybe_unload_if_idle();
        stt.maybe_unload_if_idle();
        isolation.maybe_unload_if_idle();
        thread::sleep(Duration::from_millis(5));
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "--stt-worker") {
        return leko_voice::dictation::worker_main::run(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "--isolation-worker") {
        return leko_voice::isolation::worker_main::run(&args[1..]);
    }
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
