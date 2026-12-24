use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Instant;

use serde_json::{json, Value};

use crate::isolation::stream_feed::HoldFeed;
use crate::replies::{run_turn, TurnResult, TurnSignal};
use crate::turn_context::TurnContext;
use crate::workers::{GlideWorker, KrokoSttWorker};

#[cfg(target_os = "macos")]
extern "C" {
    fn proc_pid_rusage(pid: i32, flavor: i32, buffer: *mut u8) -> i32;
}

/// Measure current process physical footprint in bytes (`ri_phys_footprint` on macOS).
pub fn process_phys_footprint_bytes() -> u64 {
    #[cfg(target_os = "macos")]
    {
        let mut buf = [0u8; 296];
        if unsafe { proc_pid_rusage(std::process::id() as i32, 4, buf.as_mut_ptr()) } == 0 {
            if let Ok(bytes) = buf[72..80].try_into() {
                return u64::from_ne_bytes(bytes);
            }
        }
        0
    }
    #[cfg(target_os = "linux")]
    {
        std::fs::read_to_string("/proc/self/status")
            .ok()
            .and_then(|s| {
                s.lines().find_map(|l| {
                    l.strip_prefix("VmRSS:")?
                        .split_whitespace()
                        .next()?
                        .parse::<u64>()
                        .ok()
                        .map(|kb| kb * 1024)
                })
            })
            .unwrap_or(0)
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        0
    }
}

pub fn default_handoff_path() -> PathBuf {
    if let Ok(p) = std::env::var("LEKO_BLOCK_HANDOFF_PATH") {
        if !p.trim().is_empty() {
            return PathBuf::from(p);
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join("Library/Application Support/Leko/block-handoff.json")
}

/// Build JSON event lines for the pill UI.
pub fn event_state(state: &str, label: Option<&str>) -> Value {
    let mut obj = json!({ "type": "state", "state": state });
    if let Some(lbl) = label {
        obj["label"] = json!(lbl);
    }
    obj
}

pub fn event_thinking(query: Option<&str>) -> Value {
    let mut obj = json!({ "type": "state", "state": "thinking" });
    if let Some(q) = query {
        obj["query"] = json!(q);
    }
    obj
}

/// What the card mic heard, for the pill's text box. It opens no bubble and is not spoken.
pub fn event_transcript(text: &str) -> Value {
    json!({ "type": "transcript", "text": text })
}

/// No model is ready: the pill opens the Models page. It is not an error state.
pub fn event_models_needed() -> Value {
    json!({ "type": "models_needed" })
}

pub fn event_speaking(text: &str, duration_ms: Option<u64>) -> Value {
    let mut obj = json!({
        "type": "state",
        "state": "speaking",
        "text": text,
        "label": crate::dialog::spec::say("pill.speaking_label", &[]),
    });
    if let Some(ms) = duration_ms {
        obj["duration_ms"] = json!(ms);
    }
    obj
}

pub fn event_draft(id: &str, name: &str, kind: &str, description: &str, intent: &str) -> Value {
    json!({
        "type": "draft",
        "draft": {
            "id": id,
            "name": name,
            "kind": kind,
            "description": description,
            "intent": intent,
        }
    })
}

pub fn event_reply_card(text: &str) -> Value {
    let mut card = json!({ "type": "reply_card", "text": text, "footer": crate::dialog::spec::current_footer(), "turn_id": crate::teacher::take_reply_turn() });
    // The Rule Form or the rules table of this reply rides next to the text and the footer.
    if let (Some(Value::Object(extra)), Some(map)) = (crate::dialog::rule_form::payload::current(), card.as_object_mut()) {
        map.extend(extra);
    }
    card
}

pub fn event_reset() -> Value {
    json!({ "type": "reset" })
}

pub fn event_card_dismiss() -> Value {
    json!({ "type": "card_dismiss" })
}

/// Map raw RMS amplitude to `[0.0, 1.0]` matching `emit_rms_level` (`floor=0.0008`, `gamma=0.48`).
pub fn rms_to_audio_level(rms: f32, ceiling: f32) -> Value {
    let floor = 0.0008_f32;
    let gamma = 0.48_f32;
    let level = if rms <= floor || ceiling <= floor {
        0.0
    } else {
        let norm = ((rms - floor) / (ceiling - floor)).clamp(0.0, 1.0);
        norm.powf(gamma)
    };
    let rounded = (f64::from(level) * 1000.0).round() / 1000.0;
    json!({ "type": "audio_level", "level": rounded })
}

/// Compute 40ms-window RMS levels over mono PCM samples for TTS waveform animation.
pub fn sample_pcm_rms_levels(pcm: &[f32], sample_rate: u32, ceiling: f32) -> Vec<Value> {
    if pcm.is_empty() || sample_rate == 0 {
        return Vec::new();
    }
    let window = ((sample_rate as usize) * 40 / 1000).max(1);
    pcm.chunks(window)
        .map(|chunk| {
            let sum_sq: f32 = chunk.iter().map(|s| s * s).sum();
            let rms = (sum_sq / chunk.len() as f32).sqrt();
            rms_to_audio_level(rms, ceiling)
        })
        .collect()
}

/// The events a handoff file may carry: the one writers send today and the rule-named one.
pub const HANDOFF_EVENTS: [&str; 2] = ["block_handoff", "rule_handoff"];

/// Consume `block-handoff.json` if its event is `block_handoff` or `rule_handoff` and
/// `id != last_id`.
pub fn consume_block_handoff(path: &Path, last_id: &mut String) -> Option<Value> {
    let raw = fs::read_to_string(path).ok()?;
    let val: Value = serde_json::from_str(&raw).ok()?;
    if !val.get("event").and_then(Value::as_str).is_some_and(|event| HANDOFF_EVENTS.contains(&event)) {
        return None;
    }
    let id = val.get("id").and_then(Value::as_str)?.to_string();
    if id.is_empty() || id == *last_id {
        return None;
    }
    *last_id = id;
    let _ = fs::remove_file(path);
    Some(val)
}

/// The words to say for a block handoff. The daemon writes them as `speech`; older writers used
/// `text`, `message` or `reply`. The first field holding non-empty text wins.
pub fn handoff_speech(handoff: &Value) -> String {
    ["speech", "text", "message", "reply"]
        .iter()
        .filter_map(|key| handoff.get(key).and_then(Value::as_str))
        .find(|text| !text.trim().is_empty())
        .unwrap_or("")
        .to_string()
}

pub use crate::isolation::{isolate_and_verify_speaker, isolate_and_verify_speaker_cancellable};

pub fn verify_speaker_voiceprint(pcm_16k: &[f32], support_dir: &Path) -> bool {
    let mut buf = pcm_16k.to_vec();
    isolate_and_verify_speaker(&mut buf, support_dir)
}

pub struct TurnRequest {
    pub support_dir: PathBuf,
    pub rules_path: PathBuf,
    pub pill_config_path: PathBuf,
    pub decision_log_path: PathBuf,
    pub stt: Arc<KrokoSttWorker>,
    pub glide: Arc<GlideWorker>,
    pub ctx: TurnContext,
    pub pcm: Vec<f32>,
    /// The hold's isolation stream, taken by the turn (dropping it stops the feeder).
    pub isolation_feed: Mutex<Option<HoldFeed>>,
    /// The card mic's stop: send the words to the pill's box and skip the AI.
    pub fill: bool,
}

/// Runs one turn on its own thread. A panic inside the turn still sends `Done` with an
/// error, so the pill never waits on a turn that died.
pub fn spawn_guarded_turn<F>(tx: mpsc::Sender<TurnSignal>, turn_id: u64, turn: F) -> JoinHandle<()>
where
    F: FnOnce(&mpsc::Sender<TurnSignal>) -> TurnResult + Send + 'static,
{
    std::thread::spawn(move || {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| turn(&tx)))
            .unwrap_or_else(|_| TurnResult::Error("turn crashed".to_string()));
        let _ = tx.send(TurnSignal::Done { turn_id, result });
    })
}

pub struct TurnRunner {
    tx: mpsc::Sender<TurnSignal>,
    rx: mpsc::Receiver<TurnSignal>,
    cancel_token: Arc<AtomicBool>,
    active_id: u64,
    next_id: u64,
    handle: Option<JoinHandle<()>>,
    started_at: Instant,
}

impl Default for TurnRunner {
    fn default() -> Self { Self::new() }
}

impl TurnRunner {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self { tx, rx, cancel_token: Arc::new(AtomicBool::new(false)), active_id: u64::MAX, next_id: 1, handle: None, started_at: Instant::now() }
    }

    pub fn is_current(&self, turn_id: u64) -> bool { self.active_id == turn_id }

    /// Milliseconds since the last turn started, for the log line when a turn ends.
    pub fn turn_ms(&self) -> u128 { self.started_at.elapsed().as_millis() }

    /// Cancels the running turn. Its late signals are no longer current and are dropped.
    pub fn cancel(&mut self) {
        self.cancel_token.store(true, Ordering::SeqCst);
        self.active_id = u64::MAX;
    }

    /// The number of the turn started last (valid right after `start`).
    pub fn last_started_id(&self) -> u64 { self.next_id - 1 }

    pub fn start(&mut self, req: TurnRequest) {
        let glide = Arc::clone(&req.glide);
        self.start_with(&glide, move |token, tx, turn_id| run_turn(&req, token, tx, turn_id));
    }

    /// Starts any turn the same way `start` does: the old turn is cancelled, the new one runs on
    /// its own thread with its own cancel token and its signals come back through `poll`.
    pub fn start_with<F>(&mut self, glide: &Arc<GlideWorker>, turn: F)
    where
        F: FnOnce(&AtomicBool, &mpsc::Sender<TurnSignal>, u64) -> TurnResult + Send + 'static,
    {
        self.cancel();
        let token = Arc::new(AtomicBool::new(false));
        self.cancel_token = Arc::clone(&token);
        let turn_id = self.next_id;
        self.next_id += 1;
        self.active_id = turn_id;
        self.started_at = Instant::now();
        glide.set_turn_cancel(Some(Arc::clone(&token)));
        let tx = self.tx.clone();
        self.handle = Some(spawn_guarded_turn(tx, turn_id, move |tx| turn(&token, tx, turn_id)));
    }

    pub fn poll(&mut self) -> Option<TurnSignal> {
        if let Some(handle) = self.handle.take() {
            if handle.is_finished() { let _ = handle.join(); } else { self.handle = Some(handle); }
        }
        self.rx.try_recv().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turn_runner_rejects_stale_ids_and_cancel_sets_token() {
        let mut runner = TurnRunner::new();
        assert!(!runner.is_current(1));
        runner.active_id = 5;
        assert!(runner.is_current(5));
        assert!(!runner.is_current(4));
        let token = Arc::clone(&runner.cancel_token);
        assert!(!token.load(Ordering::Relaxed));
        runner.cancel();
        assert!(token.load(Ordering::Relaxed));
        assert!(!runner.is_current(5), "a cancelled turn's late signals are dropped");
    }
}
