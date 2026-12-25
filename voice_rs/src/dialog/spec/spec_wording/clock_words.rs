//! A clock time with its day: the time alone for today, "tomorrow at 12:15 AM" for the next
//! calendar day and "Monday at 9:00 AM" after that.

use chrono::{DateTime, Utc};
use leko_core::domain::ProofNow;

/// `at` as it is spoken from `now`. A time on the next calendar day, midnight included, says
/// tomorrow; a time already past says the time alone.
pub fn clock_with_day(at: DateTime<Utc>, now: &ProofNow) -> String {
    let zone = now.moment.zone;
    let (local, today) = (at.with_timezone(&zone), now.moment.utc.with_timezone(&zone).date_naive());
    let time = local.format(crate::conversation::time_style::pattern());
    match (local.date_naive() - today).num_days() {
        days if days <= 0 => time.to_string(),
        1 => format!("tomorrow at {time}"),
        _ => format!("{} at {time}", local.format("%A")),
    }
}
