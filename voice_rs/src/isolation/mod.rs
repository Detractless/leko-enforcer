//! Speaker isolation for each push-to-talk turn. Turns go to the native `leko-voice
//! --isolation-worker` child, which keeps the alkove models loaded. `LEKO_ISOLATION_NATIVE=0`
//! sends them to today's one-shot Python script instead. Both paths keep the same results:
//! cancel gives false, no voiceprint or a turn under 0.2 s gives true unchanged, MATCH replaces
//! the audio and gives true, REJECT gives false, and any failure lets the turn go on unisolated.

pub mod alkove_files;
pub mod oneshot;
pub mod verdict;
pub mod worker_client;
pub mod worker_main;
pub mod worker_reply;

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

/// Shortest turn that gets checked (0.2 s at 16 kHz), as in the Python path.
const MIN_SAMPLES: usize = 3_200;

/// Native isolation is on unless `LEKO_ISOLATION_NATIVE=0`.
pub fn native_enabled() -> bool {
    std::env::var("LEKO_ISOLATION_NATIVE").map_or(true, |v| v.trim() != "0")
}

/// Isolate one turn and verify it is the user speaking. See the module notes for the results.
pub fn isolate_and_verify_speaker(pcm_16k: &mut Vec<f32>, support_dir: &Path) -> bool {
    isolate_and_verify_speaker_cancellable(pcm_16k, support_dir, None)
}

/// Cancellable variant of [`isolate_and_verify_speaker`]; cancel kills the worker and gives false.
pub fn isolate_and_verify_speaker_cancellable(
    pcm_16k: &mut Vec<f32>,
    support_dir: &Path,
    cancel: Option<&AtomicBool>,
) -> bool {
    if !native_enabled() {
        return oneshot::isolate_and_verify_speaker_cancellable(pcm_16k, support_dir, cancel);
    }
    if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
        return false;
    }
    if !support_dir.join("voiceprint.json").is_file() || pcm_16k.len() < MIN_SAMPLES {
        return true;
    }
    let models = alkove_files::models_dir();
    if !alkove_files::models_present(&models) {
        eprintln!("[leko-voice] alkove models missing in {}, turn goes on unisolated", models.display());
        return true;
    }
    worker_client::client().isolate(pcm_16k, support_dir, cancel)
}
