use chrono::{DateTime, Datelike, Duration, LocalResult, NaiveDate, NaiveDateTime, TimeZone, Utc};
use chrono_tz::Tz;

use crate::clock::Moment;
use crate::domain::dialogue_lookup::{counted, say};
use crate::models::{TimeBasedSchedule, Window};

fn resolve_local(naive: NaiveDateTime, zone: Tz) -> Option<DateTime<Utc>> {
    for offset in 0..120 {
        let candidate = naive + Duration::minutes(offset);
        match zone.from_local_datetime(&candidate) {
            LocalResult::Single(value) => return Some(value.with_timezone(&Utc)),
            LocalResult::Ambiguous(earliest, _) => return Some(earliest.with_timezone(&Utc)),
            LocalResult::None => continue,
        }
    }
    None
}

fn window_instants(
    date: NaiveDate,
    window: &Window,
    zone: Tz,
) -> Option<(DateTime<Utc>, DateTime<Utc>)> {
    let midnight = date.and_hms_opt(0, 0, 0)?;
    let start = resolve_local(midnight + Duration::minutes(window.start_minute as i64), zone)?;
    // A window that ends before it starts runs past midnight into the next day.
    let wrap = if window.end_minute < window.start_minute { 1_440 } else { 0 };
    let end = resolve_local(midnight + Duration::minutes(window.end_minute as i64 + wrap), zone)?;
    Some((start, end))
}

pub fn routine_windows(
    days: &[u32],
    windows: &[Window],
    moment: &Moment,
) -> Vec<(DateTime<Utc>, DateTime<Utc>)> {
    let today = moment.utc.with_timezone(&moment.zone).date_naive();
    let mut found = Vec::new();
    for offset in -1i64..=0 {
        let date = today + Duration::days(offset);
        let weekday = date.weekday().num_days_from_monday() + 1;
        if !days.contains(&weekday) {
            continue;
        }
        for window in windows {
            if let Some(pair) = window_instants(date, window, moment.zone) {
                found.push(pair);
            }
        }
    }
    found
}

pub fn is_time_active(schedule: &TimeBasedSchedule, moment: &Moment) -> bool {
    match schedule {
        TimeBasedSchedule::AlwaysOnSchedule => true,
        TimeBasedSchedule::OneTimeSchedule { start_at, end_at } => {
            let start = Moment::parse(start_at, moment.zone).map(|value| value.utc);
            let end = Moment::parse(end_at, moment.zone).map(|value| value.utc);
            match (start, end) {
                (Ok(start), Ok(end)) => moment.utc >= start && moment.utc < end,
                _ => false,
            }
        }
        TimeBasedSchedule::RoutineSchedule { days, windows } => {
            routine_windows(days, windows, moment)
                .iter()
                .any(|(start, end)| moment.utc >= *start && moment.utc < *end)
        }
        TimeBasedSchedule::PomodoroSchedule { .. } => {
            matches!(pomodoro_phase(schedule, moment), Some(PomodoroPhase::Work { .. }))
        }
    }
}

pub fn schedule_transition(
    schedule: &TimeBasedSchedule,
    moment: &Moment,
) -> Option<(&'static str, &'static str, DateTime<Utc>)> {
    match schedule {
        TimeBasedSchedule::AlwaysOnSchedule => None,
        TimeBasedSchedule::OneTimeSchedule { start_at, end_at } => {
            let start = Moment::parse(start_at, moment.zone).ok()?.utc;
            let end = Moment::parse(end_at, moment.zone).ok()?.utc;
            if moment.utc < start {
                Some(("One Time Schedule", "Starts", start))
            } else if moment.utc < end {
                Some(("One Time Schedule", "Ends", end))
            } else {
                None
            }
        }
        TimeBasedSchedule::RoutineSchedule { days, windows } => {
            let today = moment.utc.with_timezone(&moment.zone).date_naive();
            let mut best: Option<(&'static str, DateTime<Utc>)> = None;
            for offset in -1i64..=7 {
                let date = today + Duration::days(offset);
                let weekday = date.weekday().num_days_from_monday() + 1;
                if !days.contains(&weekday) {
                    continue;
                }
                for window in windows {
                    let Some((start, end)) = window_instants(date, window, moment.zone) else {
                        continue;
                    };
                    if moment.utc < start {
                        if best.map(|(_, b)| start < b).unwrap_or(true) {
                            best = Some(("Starts", start));
                        }
                    } else if moment.utc < end {
                        if best.map(|(_, b)| end < b).unwrap_or(true) {
                            best = Some(("Ends", end));
                        }
                    }
                }
            }
            best.map(|(tr, at)| ("Routine Schedule", tr, at))
        }
        TimeBasedSchedule::PomodoroSchedule { started_at, .. } => {
            let start = parse_start(started_at.as_deref()?)?;
            match pomodoro_phase(schedule, moment)? {
                PomodoroPhase::NotStarted => Some(("Pomodoro Schedule", "Starts", start)),
                PomodoroPhase::Work { ends_at, .. } => Some(("Pomodoro Schedule", "Ends", ends_at)),
                PomodoroPhase::Break { ends_at, .. } => Some(("Pomodoro Schedule", "Starts", ends_at)),
                PomodoroPhase::Finished => None,
            }
        }
    }
}

/// Where a Pomodoro session stands. `cycle` counts from 1. `minutes_left` rounds up, so a
/// phase with 30 seconds left still shows 1 minute.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PomodoroPhase {
    NotStarted,
    Work { minutes_left: u32, cycle: u32, cycles: u32, ends_at: DateTime<Utc> },
    Break { minutes_left: u32, cycle: u32, cycles: u32, ends_at: DateTime<Utc> },
    Finished,
}

fn parse_start(text: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(text).ok().map(|value| value.with_timezone(&Utc))
}

/// The phase of a Pomodoro schedule at `moment`, or None for any other schedule. A session
/// runs `cycles` work blocks with a break between each, so the instant the last work block
/// ends it is finished. The minute a work block ends is a break.
pub fn pomodoro_phase(schedule: &TimeBasedSchedule, moment: &Moment) -> Option<PomodoroPhase> {
    let TimeBasedSchedule::PomodoroSchedule { work_minutes, break_minutes, cycles, started_at } = schedule else {
        return None;
    };
    let Some(start) = started_at.as_deref().and_then(parse_start) else {
        return Some(PomodoroPhase::NotStarted);
    };
    let elapsed = (moment.utc - start).num_seconds();
    if elapsed < 0 {
        return Some(PomodoroPhase::NotStarted);
    }
    let work = *work_minutes as i64 * 60;
    let period = work + *break_minutes as i64 * 60;
    if period <= 0 {
        return Some(PomodoroPhase::Finished);
    }
    let index = elapsed / period;
    let into = elapsed % period;
    let cycle = index + 1;
    if cycle > *cycles as i64 || (into >= work && cycle == *cycles as i64) {
        return Some(PomodoroPhase::Finished);
    }
    let left = |end: i64| ((end - into + 59) / 60) as u32;
    let block_start = start + Duration::seconds(index * period);
    let (cycle, cycles) = (cycle as u32, *cycles);
    Some(if into < work {
        PomodoroPhase::Work { minutes_left: left(work), cycle, cycles, ends_at: block_start + Duration::seconds(work) }
    } else {
        PomodoroPhase::Break { minutes_left: left(period), cycle, cycles, ends_at: block_start + Duration::seconds(period) }
    })
}

/// What `start_pomodoro` did.
#[derive(Clone, Debug, PartialEq)]
pub enum PomodoroStart {
    /// The new schedule with `started_at` set to now.
    Started(TimeBasedSchedule),
    /// A session is running, so nothing changed.
    AlreadyRunning(PomodoroPhase),
    NotPomodoro,
}

/// Starts a session now. This is a tighten: a rule that was idle starts blocking. A running
/// session is left alone, so a second start never resets the work timer; a finished one can
/// start again.
pub fn start_pomodoro(schedule: &TimeBasedSchedule, moment: &Moment) -> PomodoroStart {
    let Some(phase) = pomodoro_phase(schedule, moment) else {
        return PomodoroStart::NotPomodoro;
    };
    if matches!(phase, PomodoroPhase::Work { .. } | PomodoroPhase::Break { .. }) {
        return PomodoroStart::AlreadyRunning(phase);
    }
    let mut started = schedule.clone();
    if let TimeBasedSchedule::PomodoroSchedule { started_at, .. } = &mut started {
        *started_at = Some(moment.utc.to_rfc3339());
    }
    PomodoroStart::Started(started)
}

/// The phase in words, from the dialogue file keys `pomodoro.phase_*`.
pub fn pomodoro_phase_text(phase: &PomodoroPhase) -> String {
    let (key, minutes_left, cycle, cycles) = match phase {
        PomodoroPhase::NotStarted => return say("pomodoro.phase_not_started", &[]),
        PomodoroPhase::Finished => return say("pomodoro.phase_finished", &[]),
        PomodoroPhase::Work { minutes_left, cycle, cycles, .. } => ("pomodoro.phase_work", minutes_left, cycle, cycles),
        PomodoroPhase::Break { minutes_left, cycle, cycles, .. } => ("pomodoro.phase_break", minutes_left, cycle, cycles),
    };
    let left = counted("pomodoro.minute", *minutes_left);
    say(key, &[("left", &left), ("cycle", &cycle.to_string()), ("cycles", &cycles.to_string())])
}

/// The start line, from `pomodoro.started`, or `pomodoro.not_pomodoro` for another schedule.
pub fn pomodoro_started_text(name: &str, schedule: &TimeBasedSchedule) -> String {
    let TimeBasedSchedule::PomodoroSchedule { work_minutes, break_minutes, cycles, .. } = schedule else {
        return say("pomodoro.not_pomodoro", &[("name", name)]);
    };
    say(
        "pomodoro.started",
        &[
            ("name", name),
            ("work", &counted("pomodoro.minute", *work_minutes)),
            ("break_minutes", &break_minutes.to_string()),
            ("cycles", &counted("pomodoro.cycle", *cycles)),
        ],
    )
}
