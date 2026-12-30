//! When a drawn rule applies and how much use it allows: schedules, days, clock times and limits.

use chrono::{DateTime, Datelike, Duration, NaiveDate, NaiveTime, TimeZone, Timelike};
use chrono_tz::Tz;
use leko_core::models::schedule::{Period, Sharing, TimeBasedSchedule, UsageLimit, Window};
use leko_core::Moment;

use super::{Missing, Part};

pub(super) fn when(part: &Part, moment: &Moment) -> Result<TimeBasedSchedule, Missing> {
    match part.kind.as_str() {
        "leko_once" => once(part, moment),
        "leko_routine" => {
            let (days, windows) = weekly_window(part)?;
            Ok(TimeBasedSchedule::RoutineSchedule { days, windows })
        }
        "leko_pomodoro" => {
            let schedule = TimeBasedSchedule::PomodoroSchedule {
                work_minutes: part.whole_minutes("WORK", "WORK_UNIT")?,
                break_minutes: part.whole_minutes("BREAK", "BREAK_UNIT")?,
                cycles: part.number("CYCLES").and_then(|n| u32::try_from(n).ok()).unwrap_or(0),
                started_at: None,
            };
            match schedule.check() {
                Ok(()) => Ok(schedule),
                Err(_) => Err(part.missing("needs 5 to 180 minutes of focus, 1 to 60 minutes of break and 1 to 12 cycles.")),
            }
        }
        _ => Ok(TimeBasedSchedule::AlwaysOnSchedule),
    }
}

/// The days and the one daily window of a routine or an edit window. A window that ends before it
/// starts runs past midnight.
pub(super) fn weekly_window(part: &Part) -> Result<(Vec<u32>, Vec<Window>), Missing> {
    let days = days(part.text("DAYS")).ok_or_else(|| part.missing(format!("has days Leko can’t read: “{}”.", part.text("DAYS"))))?;
    let minute = |key: &str| {
        let time = clock(part.text(key)).ok_or_else(|| part.missing(unread_time(part.text(key))))?;
        Ok(time.hour() * 60 + time.minute())
    };
    let (start_minute, end_minute) = (minute("START")?, minute("END")?);
    if start_minute == end_minute {
        return Err(part.missing("starts and ends at the same time."));
    }
    Ok((days, vec![Window { start_minute, end_minute }]))
}

fn unread_time(text: &str) -> String {
    format!("has a time Leko can’t read: “{text}”. Write it like 9:00 AM.")
}

/// "9 AM", "9:30 pm", "21:00", "noon" or "midnight".
fn clock(text: &str) -> Option<NaiveTime> {
    let text = text.trim().to_lowercase().replace(['.', ' '], "");
    match text.as_str() {
        "noon" => return NaiveTime::from_hms_opt(12, 0, 0),
        "midnight" => return NaiveTime::from_hms_opt(0, 0, 0),
        _ => {}
    }
    let (digits, half) = match (text.strip_suffix("am"), text.strip_suffix("pm")) {
        (Some(digits), _) => (digits, Some(0)),
        (_, Some(digits)) => (digits, Some(12)),
        _ => (text.as_str(), None),
    };
    let (hour, minute) = match digits.split_once(':') {
        Some((hour, minute)) if minute.len() == 2 => (hour.parse::<u32>().ok()?, minute.parse().ok()?),
        Some(_) => return None,
        // A bare number could be morning or evening, so it needs AM or PM.
        None => (digits.parse().ok().filter(|_| half.is_some())?, 0),
    };
    match half {
        Some(half) if (1..=12).contains(&hour) => NaiveTime::from_hms_opt(hour % 12 + half, minute, 0),
        Some(_) => None,
        None => NaiveTime::from_hms_opt(hour, minute, 0),
    }
}

const DAY_NAMES: [&str; 7] = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];

/// Monday is 1. Takes a short, full or plural name: "Tue", "Tues", "Tuesday", "Tuesdays".
fn day(text: &str) -> Option<u32> {
    let text = text.trim().trim_end_matches('.');
    let place = DAY_NAMES.iter().position(|name| text == format!("{name}s") || (text.len() >= 3 && name.starts_with(text)))?;
    Some(place as u32 + 1)
}

/// "Weekdays", "Every day", "Fri-Sun" (with any kind of dash) or "Mon, Wed and Fri".
fn days(text: &str) -> Option<Vec<u32>> {
    let text = text.trim().to_lowercase().replace(['\u{2013}', '\u{2014}'], "-").replace(" and ", ",").replace('&', ",");
    let text = if text == "every day" { "daily" } else { text.trim_start_matches("on ").trim_start_matches("every ") };
    let mut found = Vec::new();
    for item in text.split(',').map(str::trim).filter(|item| !item.is_empty()) {
        match (item, item.split_once('-')) {
            ("weekdays" | "weekday", _) => found.extend(1..=5),
            ("weekends" | "weekend", _) => found.extend(6..=7),
            ("daily" | "all days", _) => found.extend(1..=7),
            (_, Some((from, to))) => {
                let (from, to) = (day(from)?, day(to)?);
                let length = (to + 7 - from) % 7;
                found.extend((0..=length).map(|step| (from - 1 + step) % 7 + 1));
            }
            _ => found.push(day(item)?),
        }
    }
    found.sort_unstable();
    found.dedup();
    (!found.is_empty()).then_some(found)
}

fn once(part: &Part, moment: &Moment) -> Result<TimeBasedSchedule, Missing> {
    let now = moment.utc.with_timezone(&moment.zone);
    let unread = |key: &str| part.missing(unread_time(part.text(key)));
    let start = date_time(part.text("START"), now, now.date_naive()).ok_or_else(|| unread("START"))?;
    let mut end = date_time(part.text("END"), now, start.date_naive()).ok_or_else(|| unread("END"))?;
    // "10 PM to 6 AM" with no day on the end means the next morning.
    if end <= start && clock(part.text("END")).is_some() {
        end = date_time(part.text("END"), now, start.date_naive() + Duration::days(1)).ok_or_else(|| unread("END"))?;
    }
    if end <= start {
        return Err(part.missing("ends before it starts."));
    }
    if end <= now {
        return Err(part.missing("has a time that has already passed."));
    }
    Ok(TimeBasedSchedule::OneTimeSchedule { start_at: start.to_rfc3339(), end_at: end.to_rfc3339() })
}

/// "Now", "In 30 minutes", "Tomorrow 9 AM", "Friday 9 AM", "2027-01-05 9 AM" or a time alone,
/// which falls on `fallback`.
fn date_time(text: &str, now: DateTime<Tz>, fallback: NaiveDate) -> Option<DateTime<Tz>> {
    let text = text.trim().to_lowercase().replace(" at ", " ");
    if text == "now" {
        return Some(now);
    }
    if let Some(wait) = text.strip_prefix("in ") {
        let (amount, unit) = wait.trim().split_once(' ')?;
        let amount = i64::from(amount.parse::<u16>().ok()?);
        let wait = match unit.trim().trim_end_matches('s') {
            "minute" | "min" => Duration::minutes(amount),
            "hour" | "hr" => Duration::hours(amount),
            "day" => Duration::days(amount),
            _ => return None,
        };
        return Some(now + wait);
    }
    let (date, time) = match clock(&text) {
        Some(time) => (fallback, time),
        None => {
            let (first, rest) = text.split_once(' ')?;
            (date(first.trim_end_matches(','), now)?, clock(rest)?)
        }
    };
    now.timezone().from_local_datetime(&date.and_time(time)).earliest()
}

fn date(text: &str, now: DateTime<Tz>) -> Option<NaiveDate> {
    let today = now.date_naive();
    match text {
        "today" => Some(today),
        "tomorrow" => today.succ_opt(),
        _ => match day(text) {
            // The next such day, today included.
            Some(day) => Some(today + Duration::days(i64::from((day + 7 - today.weekday().number_from_monday()) % 7))),
            None => NaiveDate::parse_from_str(text, "%Y-%m-%d").ok(),
        },
    }
}

pub(super) fn limit(part: &Part) -> Result<UsageLimit, Missing> {
    let period = match part.text("PERIOD") {
        "Daily" => Period::Daily,
        "Weekly" => Period::Weekly,
        "Monthly" => Period::Monthly,
        _ => return Err(part.missing("can only start over each day, week or month so far.")),
    };
    if part.kind == "leko_session_limit" {
        let max_sessions = part.number("MAX").and_then(|n| u32::try_from(n).ok());
        let max_sessions = max_sessions.ok_or_else(|| part.missing("has a number Leko can’t read."))?;
        return Ok(UsageLimit::SessionLimit { max_sessions, period });
    }
    let sharing = if part.text("SHARING") == "Separate" { Sharing::Separate } else { Sharing::Shared };
    Ok(UsageLimit::TimeLimit { minutes: part.whole_minutes("LIMIT_AMOUNT", "LIMIT_UNIT")?, period, sharing })
}
