//! Spoken counts in one place: "1 minute" and "2 minutes", focus time in minutes, and the
//! dialogue key for a count of exactly one.

use crate::domain::dialogue_lookup as spec;

/// "1 minute" or "{n} minutes".
pub fn minutes_text(n: u64) -> String {
    if n == 1 { "1 minute".to_string() } else { format!("{n} minutes") }
}

/// "1 second" or "{n} seconds".
pub fn seconds_text(n: u64) -> String {
    if n == 1 { "1 second".to_string() } else { format!("{n} seconds") }
}

/// Whole minutes, rounded up and at least one, for a wait in seconds.
pub fn wait_minutes(seconds: u64) -> u64 {
    seconds.div_ceil(60).max(1)
}

/// Focus time as people say it: "25 minutes", "1 minute 30 seconds", "45 seconds".
pub fn focus_time(seconds: u64) -> String {
    let (minutes, rest) = (seconds / 60, seconds % 60);
    match (minutes, rest) {
        (0, rest) => seconds_text(rest),
        (minutes, 0) => minutes_text(minutes),
        (minutes, rest) => format!("{} {}", minutes_text(minutes), seconds_text(rest)),
    }
}

/// The key to say for `count`: `{key}_one` when the count is exactly one, else `key`.
pub fn count_key(key: &str, count: u64) -> String {
    if count == 1 { format!("{key}_one") } else { key.to_string() }
}

/// `say` for a key that has a `_one` sibling for a count of one.
pub fn say_counted(key: &str, count: u64, slots: &[(&str, &str)]) -> String {
    spec::say(&count_key(key, count), slots)
}
