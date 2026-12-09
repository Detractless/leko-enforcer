//! Edit windows and the active schedule buffer. Windows that end before they start wrap past
//! midnight and belong to the day they start on.

use chrono::Duration;

use crate::clock::Moment;
use crate::domain::schedule_eval::{is_time_active, routine_windows};
use crate::models::{TimeBasedSchedule, Window};

/// True when `moment` is inside one of the windows on one of the days, in the moment's zone.
pub fn in_edit_window(days: &[u32], windows: &[Window], moment: &Moment) -> bool {
    routine_windows(days, windows, moment)
        .iter()
        .any(|(start, end)| moment.utc >= *start && moment.utc < *end)
}

/// The longest buffer checked, one day each way.
pub const MAX_BUFFER_MINUTES: u32 = 1_440;

/// True when the schedule is off now and for `buffer_minutes` before and after. Windows are
/// whole minutes, so checking every minute from now minus the buffer to now plus the buffer
/// finds any window that overlaps that span.
pub fn schedule_clear(schedule: &TimeBasedSchedule, buffer_minutes: u32, moment: &Moment) -> bool {
    let buffer = buffer_minutes.min(MAX_BUFFER_MINUTES) as i64;
    (-buffer..=buffer).all(|offset| {
        let probe = Moment { utc: moment.utc + Duration::minutes(offset), zone: moment.zone };
        !is_time_active(schedule, &probe)
    })
}
