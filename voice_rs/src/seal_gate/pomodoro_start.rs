//! Maeve's "start pomodoro for RULE": starts a Pomodoro session the same way
//! `leko start-pomodoro` does. Starting only adds blocking, so it needs no seal proof. A running
//! session, in work or in a break, is left alone, and a rule with no Pomodoro schedule is never
//! changed.

use std::path::Path;

use leko_core::domain::{pomodoro_phase_text, pomodoro_started_text, start_pomodoro, PomodoroStart};
use leko_core::store::native_json::NativeStore;
use leko_core::Moment;

use super::rule_match::named_rules;
use super::unsaved_reply;
use crate::dialog::spec;

/// Starts a session on each named rule and saves once if any started.
pub fn start(store: &mut NativeStore, said: &[String], site: Option<String>, rules_path: &Path, now: &Moment) -> String {
    let named = named_rules(&store.rules, said, site.as_deref());
    if named.is_empty() {
        return spec::say("errors.which_rule", &[]);
    }
    start_on(store, named, rules_path, now)
}

/// Starts a session on each rule at these places in the store and saves once if any started.
pub fn start_on(store: &mut NativeStore, named: Vec<usize>, rules_path: &Path, now: &Moment) -> String {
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
    if changed && leko_core::store::atomic::save(rules_path, store).is_err() {
        return unsaved_reply();
    }
    replies.join(" ")
}
