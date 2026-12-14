//! The period a usage question names, the dates it covers and times written two ways: as words
//! for a spoken answer ("1 hour 12 minutes") and short for a list ("6h 10m"). A time of 24 hours
//! or more stays in hours, never days.

use chrono::{Datelike, Duration, NaiveDate};
use leko_core::domain::ProofNow;

use crate::dialog::spec;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Period {
    Today,
    Yesterday,
    ThisWeek,
    Last7,
    ThisMonth,
}

/// The period the (normalized) words name; today when none is named.
pub fn read(text: &str) -> Period {
    let has = |words: &[&str]| words.iter().any(|w| text.contains(w));
    if has(&["yesterday"]) {
        Period::Yesterday
    } else if has(&["this week", "so far this week"]) {
        Period::ThisWeek
    } else if has(&["last 7 days", "past 7 days", "last seven days", "past seven days", "past week", "7 days", "seven days"]) {
        Period::Last7
    } else if has(&["this month"]) {
        Period::ThisMonth
    } else {
        Period::Today
    }
}

/// The words of `period` as they sit in a reply ("today", "this week").
pub fn say(period: Period) -> String {
    match period {
        Period::Today => spec::say("usage.period_today", &[]),
        Period::Yesterday => spec::say("usage.period_yesterday", &[]),
        Period::ThisWeek => spec::say("usage.period_week", &[]),
        Period::Last7 => spec::say("usage.period_last7", &[]),
        Period::ThisMonth => spec::say("usage.period_month", &[]),
    }
}

/// The local date of `now`.
pub fn today(now: &ProofNow) -> NaiveDate {
    now.moment.utc.with_timezone(&now.moment.zone).date_naive()
}

/// The dates `period` covers, oldest first, ending at the last day it counts.
pub fn dates(period: Period, now: &ProofNow) -> Vec<NaiveDate> {
    let end = today(now);
    let start = match period {
        Period::Today => end,
        Period::Yesterday => end - Duration::days(1),
        Period::ThisWeek => end - Duration::days(end.weekday().num_days_from_monday() as i64),
        Period::Last7 => end - Duration::days(6),
        Period::ThisMonth => end.with_day(1).unwrap_or(end),
    };
    let last = if period == Period::Yesterday { start } else { end };
    let mut days = Vec::new();
    let mut day = start;
    while day <= last {
        days.push(day);
        day += Duration::days(1);
    }
    days
}

fn plural(n: u64, one: &str, many: &str) -> String {
    spec::say(if n == 1 { one } else { many }, &[])
}

/// A time as words: "1 hour 12 minutes", "45 minutes", "less than a minute".
pub fn spoken(seconds: u64) -> String {
    let (h, m) = (seconds / 3600, seconds % 3600 / 60);
    let (hu, mu) = (plural(h, "usage.unit_hour", "usage.unit_hours"), plural(m, "usage.unit_minute", "usage.unit_minutes"));
    let (hs, ms) = (h.to_string(), m.to_string());
    match (h, m) {
        (0, 0) => spec::say("usage.under_minute", &[]),
        (0, _) => spec::say("usage.spoken_m", &[("m", &ms), ("mu", &mu)]),
        (_, 0) => spec::say("usage.spoken_h", &[("h", &hs), ("hu", &hu)]),
        _ => spec::say("usage.spoken_hm", &[("h", &hs), ("hu", &hu), ("m", &ms), ("mu", &mu)]),
    }
}

/// A time short: "6h 10m", "45m", "26h 5m", "0m".
pub fn short(seconds: u64) -> String {
    let (h, m) = (seconds / 3600, seconds % 3600 / 60);
    if h == 0 { format!("{m}m") } else { format!("{h}h {m}m") }
}

#[cfg(test)]
mod tests {
    use super::*;
    use leko_core::Moment;

    fn at(utc: &str) -> ProofNow {
        ProofNow { moment: Moment::parse(utc, "UTC".parse().unwrap()).unwrap(), uptime_ms: 1, boot: "b".into() }
    }

    #[test]
    fn periods_cover_the_right_dates() {
        let thursday = at("2026-12-10T14:42:00Z");
        assert_eq!(dates(Period::Today, &thursday).len(), 1);
        assert_eq!(dates(Period::ThisWeek, &thursday).first().map(|d| d.to_string()), Some("2026-12-07".into()));
        assert_eq!(dates(Period::Last7, &thursday).len(), 7);
        assert_eq!(dates(Period::Yesterday, &thursday), vec![NaiveDate::from_ymd_opt(2026, 12, 9).unwrap()]);
        assert_eq!(dates(Period::ThisMonth, &thursday).len(), 10);
        assert_eq!(read("what did i use most this week"), Period::ThisWeek);
        assert_eq!(read("how much time on youtube"), Period::Today);
    }

    #[test]
    fn short_times_never_use_days() {
        assert_eq!((short(26 * 3600 + 5 * 60), short(59), short(3720)), ("26h 5m".to_string(), "0m".to_string(), "1h 2m".to_string()));
    }
}
