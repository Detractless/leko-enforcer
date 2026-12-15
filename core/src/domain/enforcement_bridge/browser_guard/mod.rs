//! Shared browser guard pieces: the known-browser list, per-browser heartbeat files, heartbeat
//! judging and timings, the guard's status, event and countdown files, spoken lines, and native
//! host manifest repair. The native host, enforcer, CLI and voice all use these.

pub mod browser_catalog;
pub mod browser_discovery;
pub mod guard_files;
pub mod guard_speech;
pub mod heartbeat_file;
pub mod heartbeat_judge;
pub mod host_manifests;

pub use browser_catalog::{browser_by_bundle_id, fold_to_browser, spoken_name, HostManifestKind, KnownBrowser, KNOWN_BROWSERS};
pub use browser_discovery::browser_classifier::{classify, AppFacts, BrowserVerdict, EMBEDDED_FRAMEWORKS};
pub use browser_discovery::data_root_scan::{find_manifest_roots, scan_chromium_roots, ManifestRoot, RootScan, SKIP_SUPPORT};
pub use guard_files::{
    append_guard_event, append_named_guard_event, countdown_path, events_after, events_path, heartbeat_dir, read_json, status_path,
    write_json_atomic, BrowserProtection, BrowserStatusEntry, GuardEvent, GuardEventKind, GuardEventLog, GuardStatus,
    JsonRead,
};
pub use guard_speech::{event_line, repair_line, speakable_name, status_line};
pub use heartbeat_file::{
    heartbeat_file, is_pinned_extension, is_valid_bundle_id, pinned_origin, read_heartbeat, write_heartbeat, HeartbeatRecord, HOST_NAME,
    PINNED_EXTENSION_ID, PINNED_GECKO_ID,
};
pub use heartbeat_judge::{
    heartbeat_age_ms, judge_heartbeat, private_access_off, CLOCK_JUMP_MS, COUNTDOWN_MS, FORCE_QUIT_AFTER_MS, FRESH_FOR_MS, FUTURE_SKEW_MS,
    HEARTBEAT_EVERY_MS, STARTUP_GRACE_MS,
};
pub use host_manifests::{host_binary_path, manifest_path, repair_host_manifests, repair_in_roots, repair_summary, RepairOutcome, RepairResult};
