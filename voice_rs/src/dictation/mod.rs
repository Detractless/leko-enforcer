//! Kroko speech-to-text for push-to-talk turns.
//! `persistent` keeps one `leko-voice --stt-worker` child (`worker_main`, over the pure Rust
//! `msi-kroko-stt` crate) loaded between turns, with `idle_gate` killing it after an idle timeout
//! (`idle_settings`). A failed worker falls back to a one-turn child; `kroko_model_file` finds
//! and vets the `.krokom` model.

pub mod idle_gate;
pub mod idle_settings;
pub mod kroko_model_file;
pub mod persistent;
pub mod worker_main;
