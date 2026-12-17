use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Period {
    Daily,
    Weekly,
    Monthly,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Window {
    pub start_minute: u32,
    pub end_minute: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum TimeBasedSchedule {
    AlwaysOnSchedule,
    OneTimeSchedule { start_at: String, end_at: String },
    RoutineSchedule { days: Vec<u32>, windows: Vec<Window> },
    /// Work blocks with breaks between them, from `started_at`. Idle before a start and after
    /// the last work block.
    PomodoroSchedule { work_minutes: u32, break_minutes: u32, cycles: u32, started_at: Option<String> },
}

/// Pomodoro limits: work 5 to 180 minutes, break 1 to 60, cycles 1 to 12.
pub const POMODORO_WORK_MINUTES: (u32, u32) = (5, 180);
pub const POMODORO_BREAK_MINUTES: (u32, u32) = (1, 60);
pub const POMODORO_CYCLES: (u32, u32) = (1, 12);

impl TimeBasedSchedule {
    /// Checks the Pomodoro limits and that `started_at` is empty or valid RFC 3339.
    pub fn check(&self) -> Result<(), String> {
        let TimeBasedSchedule::PomodoroSchedule { work_minutes, break_minutes, cycles, started_at } = self else {
            return Ok(());
        };
        let within = |value: &u32, (low, high): (u32, u32)| (low..=high).contains(value);
        if !within(work_minutes, POMODORO_WORK_MINUTES) {
            return Err("work_minutes must be 5 to 180".to_string());
        }
        if !within(break_minutes, POMODORO_BREAK_MINUTES) {
            return Err("break_minutes must be 1 to 60".to_string());
        }
        if !within(cycles, POMODORO_CYCLES) {
            return Err("cycles must be 1 to 12".to_string());
        }
        match started_at {
            Some(text) if chrono::DateTime::parse_from_rfc3339(text).is_err() => {
                Err("started_at must be RFC 3339".to_string())
            }
            _ => Ok(()),
        }
    }
}

impl TimeBasedSchedule {
    /// The Title Case ladder name of this kind of schedule.
    pub fn display_name(&self) -> &'static str {
        match self {
            TimeBasedSchedule::AlwaysOnSchedule => "Always On Schedule",
            TimeBasedSchedule::OneTimeSchedule { .. } => "One-Time Schedule",
            TimeBasedSchedule::RoutineSchedule { .. } => "Routine Schedule",
            TimeBasedSchedule::PomodoroSchedule { .. } => "Pomodoro Schedule",
        }
    }
}

impl UsageLimit {
    /// The Title Case ladder name of this kind of usage limit.
    pub fn display_name(&self) -> &'static str {
        match self {
            UsageLimit::TimeLimit { .. } => "Time Limit",
            UsageLimit::SessionLimit { .. } => "Session Limit",
        }
    }
}

impl Default for TimeBasedSchedule {
    fn default() -> Self {
        TimeBasedSchedule::AlwaysOnSchedule
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum UsageLimit {
    TimeLimit {
        minutes: u32,
        period: Period,
        /// A rule saved before this setting existed has none and shares one counter.
        #[serde(default, skip_serializing_if = "Sharing::is_shared")]
        sharing: Sharing,
    },
    SessionLimit { max_sessions: u32, period: Period },
}

/// Whether a website time limit is one counter for all the rule's sites or one per site.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Sharing {
    #[default]
    Shared,
    Separate,
}

impl Sharing {
    pub fn is_shared(&self) -> bool {
        *self == Sharing::Shared
    }

    pub fn word(&self) -> &'static str {
        match self {
            Sharing::Shared => "shared",
            Sharing::Separate => "separate",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[serde(deny_unknown_fields)]
pub struct Schedule {
    #[serde(default)]
    pub time_based: TimeBasedSchedule,
    #[serde(default)]
    pub usage_based: Option<UsageLimit>,
}
