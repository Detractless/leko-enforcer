//! Applies a read edit to a copy of a rule and works out the direction the edit gate judges it by.
//! The direction is core's own `direction_of`, so a rename and a pause are not weakenings and a
//! schedule or target change is. An edit the rule type cannot take builds nothing.

use leko_core::domain::{direction_of, ProofNow};
use leko_core::models::{Schedule, Target, TimeBasedSchedule, UsageLimit};
use leko_core::TechnologyManagementRule as Rule;

use super::read_edit::{field_of, Edit};
use crate::dialog::actions::apply_rule::schedule_for;
use crate::dialog::applied_edit::Change;
use crate::dialog::applied_edit::Done;

fn merged(old: &[String], given: &[String], remove: bool) -> Vec<String> {
    if remove {
        return old.iter().filter(|item| !given.contains(item)).cloned().collect();
    }
    let mut all = old.to_vec();
    all.extend(given.iter().filter(|item| !old.contains(item)).cloned());
    all
}

/// The target with the sites or apps of the edit added or removed; None when the rule type has none
/// of them or nothing would be left.
fn retarget(target: &Target, edit: &Edit) -> Option<Target> {
    let new = match (target, edit) {
        (Target::SpecificWebsites { sites }, Edit::Sites { sites: given, remove }) => Target::SpecificWebsites { sites: merged(sites, given, *remove) },
        (Target::AllowOnlyWebsites { allowed_sites, allowed_topics }, Edit::Sites { sites: given, remove }) => {
            Target::AllowOnlyWebsites { allowed_sites: merged(allowed_sites, given, *remove), allowed_topics: allowed_topics.clone() }
        }
        (Target::SpecificApps { apps }, Edit::Apps { apps: given, remove }) => {
            let ids: Vec<String> = given.iter().map(|app| app.bundle_id.clone()).collect();
            Target::SpecificApps { apps: merged(apps, &ids, *remove) }
        }
        (Target::AllowOnlyApps { allowed_apps }, Edit::Apps { apps: given, remove }) => {
            let ids: Vec<String> = given.iter().map(|app| app.bundle_id.clone()).collect();
            Target::AllowOnlyApps { allowed_apps: merged(allowed_apps, &ids, *remove) }
        }
        (Target::WholeDevice { .. }, Edit::Device(action)) => Target::WholeDevice { action: *action },
        _ => return None,
    };
    (new != *target).then_some(new)
}

fn retime(old: &Rule, edit: &Edit, now: &ProofNow) -> Option<Schedule> {
    let (time_based, usage_based) = match edit {
        Edit::Span(span) => (schedule_for(*span, now)?, None),
        Edit::Routine(days, window) => (TimeBasedSchedule::RoutineSchedule { days: days.clone(), windows: vec![window.clone()] }, None),
        Edit::Pomodoro(work_minutes, break_minutes, cycles) => (
            TimeBasedSchedule::PomodoroSchedule {
                work_minutes: *work_minutes,
                break_minutes: *break_minutes,
                cycles: *cycles,
                started_at: Some(now.moment.utc.to_rfc3339()),
            },
            None,
        ),
        Edit::Usage(limit) => {
            let mut limit = limit.clone();
            if let (Some(UsageLimit::TimeLimit { sharing: old_sharing, .. }), UsageLimit::TimeLimit { sharing, .. }) = (&old.schedule.usage_based, &mut limit) {
                *sharing = *old_sharing;
            }
            (TimeBasedSchedule::AlwaysOnSchedule, Some(limit))
        }
        _ => return None,
    };
    let new = Schedule { time_based, usage_based };
    (new != old.schedule).then_some(new)
}

/// The change `edit` makes to `old`, ready for `applied_edit::commit`.
pub fn build(old: &Rule, edit: &Edit, now: &ProofNow) -> Option<Change> {
    let mut new = old.clone();
    let verb = match edit {
        Edit::Rename(name) if *name != old.name => {
            new.name = name.clone();
            "rules.verbs.renaming"
        }
        Edit::Enabled(on) if *on != old.enabled => {
            new.enabled = *on;
            if *on { "rules.verbs.turning_on" } else { "rules.verbs.turning_off" }
        }
        Edit::Penalty(penalty) if !old.target.is_whole_device() && old.penalty != Some(*penalty) => {
            new.penalty = Some(*penalty);
            "rules.verbs.changing"
        }
        Edit::Span(_) | Edit::Routine(..) | Edit::Pomodoro(..) | Edit::Usage(_) => {
            new.schedule = retime(old, edit, now)?;
            "rules.verbs.changing"
        }
        Edit::Sharing(choice) => {
            let many = matches!(&old.target, Target::SpecificWebsites { sites } if sites.len() >= 2);
            match (&mut new.schedule.usage_based, many) {
                (Some(UsageLimit::TimeLimit { sharing, .. }), true) if sharing != choice => *sharing = *choice,
                _ => return None,
            }
            "rules.verbs.changing"
        }
        Edit::Sites { .. } | Edit::Apps { .. } | Edit::Device(_) => {
            new.target = retarget(&old.target, edit)?;
            "rules.verbs.changing"
        }
        _ => return None,
    };
    new.validate().ok()?;
    let direction = direction_of(old, &new);
    let done = match edit {
        Edit::Rename(_) => Done::Rename,
        Edit::Enabled(_) => Done::Toggle,
        _ => Done::Field,
    };
    Some(Change { new, field: field_of(edit), direction, verb, done })
}
