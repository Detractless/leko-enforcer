//! Starts a Pomodoro session the same way `leko start-pomodoro` does. Starting only adds
//! blocking, so it needs no seal proof. A running session, in work or in a break, is left alone,
//! and a rule with no Pomodoro schedule is never changed.

use std::path::Path;

use crate::domain::dialogue_lookup as spec;
use crate::domain::{pomodoro_phase_text, pomodoro_started_text, start_pomodoro, PomodoroStart};
use crate::store::native_json::NativeStore;
use crate::Moment;

use super::gated_change::unsaved_reply;

/// Starts a session on each rule at these places in the store and saves once if any started.
pub fn start_on(store: &mut NativeStore, named: Vec<usize>, rules_path: &Path, now: &Moment) -> String {
    let before = store.clone();
    let stamp = now.utc.to_rfc3339();
    let mut replies = Vec::new();
    let mut changed = false;
    for index in named {
        let rule = &mut store.rules[index];
        let reply = match start_pomodoro(&rule.schedule.time_based, now) {
            PomodoroStart::NotPomodoro => spec::say("pomodoro.not_pomodoro", &[("name", &rule.name)]),
            PomodoroStart::AlreadyRunning(phase) => {
                spec::say("pomodoro.already_running", &[("name", &rule.name), ("phase", &pomodoro_phase_text(&phase))])
            }
            PomodoroStart::Started(schedule) => {
                rule.schedule.time_based = schedule;
                rule.updated_at = stamp.clone();
                changed = true;
                pomodoro_started_text(&rule.name, &rule.schedule.time_based)
            }
        };
        replies.push(reply);
    }
    if changed && crate::store::atomic::save_over(rules_path, &before, store).is_err() {
        return unsaved_reply();
    }
    replies.join(" ")
}
