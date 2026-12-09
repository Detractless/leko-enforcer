use chrono_tz::America::New_York;
use chrono_tz::UTC;
use leko_core::domain::{allow_edit, is_time_active, EditDecision, SealProof};
use leko_core::models::{Schedule, Seal, TimeBasedSchedule, Window};

use crate::{at_in, sealed, weaken};

fn overnight() -> Window {
    Window { start_minute: 22 * 60, end_minute: 6 * 60 }
}

#[test]
fn edit_windows_and_active_schedule_with_buffer_are_enforced() {
    // Monday only, 22:00 to 06:00 New York time: Monday night into Tuesday morning.
    let rule = sealed(Seal::EditWindowSeal { days: vec![1], windows: vec![overnight()] });
    let none = SealProof::default();
    let check = |text: &str| allow_edit(&rule, &weaken(), &at_in(text, New_York), &none);
    assert_eq!(check("2026-03-03T03:59:00Z"), EditDecision::Allowed, "Mon 22:59 local");
    assert_eq!(check("2026-03-03T10:59:00Z"), EditDecision::Allowed, "Tue 05:59 local, after midnight");
    assert_eq!(check("2026-03-03T11:00:00Z"), EditDecision::Blocked, "Tue 06:00 local, the window ended");
    assert_eq!(check("2026-03-03T02:59:00Z"), EditDecision::Blocked, "Mon 21:59 local");
    assert_eq!(check("2026-03-04T03:30:00Z"), EditDecision::Blocked, "Tue 22:30 local is not a Monday window");
    assert_eq!(
        allow_edit(&rule, &weaken(), &at_in("2026-03-03T02:59:00Z", UTC), &none),
        EditDecision::Allowed,
        "the same instant read in UTC is Tuesday 02:59, inside Monday night, so the zone decides"
    );
    let empty = sealed(Seal::EditWindowSeal { days: vec![], windows: vec![overnight()] });
    assert_eq!(allow_edit(&empty, &weaken(), &at_in("2026-03-03T03:59:00Z", New_York), &none), EditDecision::Blocked);

    // Blocks every night 22:00 to 06:00 UTC; edits need 30 minutes clear on both sides.
    let mut guarded = sealed(Seal::ActiveScheduleSeal { buffer_minutes: 30 });
    guarded.schedule = Schedule {
        time_based: TimeBasedSchedule::RoutineSchedule { days: (1..=7).collect(), windows: vec![overnight()] },
        usage_based: None,
    };
    assert!(is_time_active(&guarded.schedule.time_based, &at_in("2026-03-02T23:00:00Z", UTC)), "overnight routines run");
    let claimed = SealProof { schedule_clear: true, ..SealProof::default() };
    let edit_at = |text: &str| allow_edit(&guarded, &weaken(), &at_in(text, UTC), &claimed);
    assert_eq!(edit_at("2026-03-02T21:29:00Z"), EditDecision::Allowed, "clear until 21:59");
    assert_eq!(edit_at("2026-03-02T21:31:00Z"), EditDecision::Blocked, "the block starts inside the buffer");
    assert_eq!(edit_at("2026-03-02T23:00:00Z"), EditDecision::Blocked, "a claimed proof never beats an active schedule");
    assert_eq!(edit_at("2026-03-03T02:00:00Z"), EditDecision::Blocked, "after midnight it is still on");
    assert_eq!(edit_at("2026-03-03T06:29:00Z"), EditDecision::Blocked, "it ended inside the buffer");
    assert_eq!(edit_at("2026-03-03T06:31:00Z"), EditDecision::Allowed);

    let always = sealed(Seal::ActiveScheduleSeal { buffer_minutes: 0 });
    assert_eq!(allow_edit(&always, &weaken(), &at_in("2026-03-03T12:00:00Z", UTC), &claimed), EditDecision::Blocked);
}
