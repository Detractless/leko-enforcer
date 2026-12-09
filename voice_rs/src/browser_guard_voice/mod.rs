//! Maeve and the browser guard: speaks the guard's warning and close events, answers "is my
//! browser protected", and runs "fix browser protection". Reads the files the enforcer writes
//! and never writes them.

pub mod event_poller;
pub mod status_reply;

pub use event_poller::EventPoller;
pub use status_reply::{answer, ask_kind, reply, Ask};
