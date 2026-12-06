//! Kroko speech-to-text for push-to-talk turns.
//! `persistent` keeps one `leko-voice --stt-worker` child (`worker_main`, over `sherpa_ffi`)
//! loaded between turns. `oneshot` spawns `sherpa-onnx-offline` per turn and is the fallback.

pub mod oneshot;
pub mod persistent;
pub mod sherpa_ffi;
pub mod worker_main;
