//! Judge one browser's newest heartbeat, using the enforcement bridge states. Only a heartbeat
//! from the pinned extension, with incognito access, at most 15 s old by the enforcer's clock and
//! not more than 2 s in the future, is Healthy.

use super::super::ExtensionStatus;
use super::guard_files::JsonRead;
use super::heartbeat_file::{is_pinned_extension, HeartbeatRecord};

/// The extension sends a heartbeat this often.
pub const HEARTBEAT_EVERY_MS: i64 = 5_000;
/// A heartbeat older than this is stale.
pub const FRESH_FOR_MS: i64 = 15_000;
/// A heartbeat stamped further than this in the future is stale.
pub const FUTURE_SKEW_MS: i64 = 2_000;
/// A browser launched less than this ago, or every browser after a wake, gets grace.
pub const STARTUP_GRACE_MS: i64 = 20_000;
/// An unprotected browser is closed this long after its warning.
pub const COUNTDOWN_MS: i64 = 30_000;
/// A browser still running this long after the quit request is force-quit.
pub const FORCE_QUIT_AFTER_MS: i64 = 5_000;
/// A gap between enforcer ticks longer than this means sleep, wake or a clock jump.
pub const CLOCK_JUMP_MS: i64 = 30_000;

/// The state of one browser's heartbeat at `now_ms`, for the browser's main bundle id.
pub fn judge_heartbeat(read: &JsonRead<HeartbeatRecord>, bundle_id: &str, now_ms: i64) -> ExtensionStatus {
    let record = match read {
        JsonRead::Missing => return ExtensionStatus::Missing,
        JsonRead::Bad(_) => return ExtensionStatus::Unknown,
        JsonRead::Ok(record) => record,
    };
    if record.bundle_id != bundle_id {
        return ExtensionStatus::Unknown;
    }
    if !is_pinned_extension(&record.extension_id) || !record.incognito_allowed {
        return ExtensionStatus::Disabled;
    }
    if record.received_at_ms > now_ms.saturating_add(FUTURE_SKEW_MS) {
        return ExtensionStatus::Detached;
    }
    if now_ms.saturating_sub(record.received_at_ms) > FRESH_FOR_MS {
        return ExtensionStatus::Detached;
    }
    ExtensionStatus::Healthy
}

/// True when the pinned extension is running and fresh but not allowed in private windows: the
/// one fix the user needs is the browser's Allow in Incognito or Allow in Private switch.
pub fn private_access_off(read: &JsonRead<HeartbeatRecord>, bundle_id: &str, now_ms: i64) -> bool {
    let JsonRead::Ok(record) = read else { return false };
    let age = now_ms.saturating_sub(record.received_at_ms);
    record.bundle_id == bundle_id
        && is_pinned_extension(&record.extension_id)
        && !record.incognito_allowed
        && age <= FRESH_FOR_MS
        && record.received_at_ms <= now_ms.saturating_add(FUTURE_SKEW_MS)
}

/// Age of a readable heartbeat at `now_ms` (negative when stamped in the future).
pub fn heartbeat_age_ms(read: &JsonRead<HeartbeatRecord>, now_ms: i64) -> Option<i64> {
    match read {
        JsonRead::Ok(record) => Some(now_ms.saturating_sub(record.received_at_ms)),
        _ => None,
    }
}
