//! Idle-unload settings for the two worker kinds that share the idle gate.
//!
//! Speech (`LEKO_STT_IDLE_UNLOAD_SECONDS`) unloads after 15 s: the Kroko model maps from disk in
//! milliseconds, so a cold start is cheap and the child gives its RAM back soon. The isolation
//! worker (`LEKO_ISOLATION_IDLE_UNLOAD_SECONDS`) keeps 300 s: its reload is far slower.
//! 0 never unloads; an empty or non-numeric value uses the default.

use std::time::Duration;

pub const SPEECH_IDLE_DEFAULT_SECONDS: u64 = 15;
pub const ISOLATION_IDLE_DEFAULT_SECONDS: u64 = 300;

fn seconds_from(var: &str, default: u64) -> Duration {
    let secs = std::env::var(var).ok().and_then(|s| s.trim().parse::<u64>().ok()).unwrap_or(default);
    Duration::from_secs(secs)
}

/// `LEKO_STT_IDLE_UNLOAD_SECONDS`, else 15 s.
pub fn speech_idle_timeout() -> Duration {
    seconds_from("LEKO_STT_IDLE_UNLOAD_SECONDS", SPEECH_IDLE_DEFAULT_SECONDS)
}

/// `LEKO_ISOLATION_IDLE_UNLOAD_SECONDS`, else 300 s.
pub fn isolation_idle_timeout() -> Duration {
    seconds_from("LEKO_ISOLATION_IDLE_UNLOAD_SECONDS", ISOLATION_IDLE_DEFAULT_SECONDS)
}
