//! Kroko speech-to-text for push-to-talk turns.
//! `persistent` keeps one `leko-voice --stt-worker` child (`worker_main`, over `sherpa_ffi`)
//! loaded between turns, with `idle_gate` killing it after an idle timeout. `oneshot` spawns `sherpa-onnx-offline` per turn and is the fallback.

pub mod idle_gate;
pub mod oneshot;
pub mod persistent;
pub mod sherpa_ffi;
pub mod worker_main;
