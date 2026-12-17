//! The capability list: every kind of target, schedule, usage limit, seal, pass, penalty,
//! change direction and edit decision Leko knows. Each name comes from a match with one arm per
//! variant and no catch-all arm, so adding a variant is a build error here until it is listed.

use crate::domain::{ChangeDirection, EditDecision};
use crate::models::{
    CustomVerifierSpec, DeviceAction, Pass, PassCap, PassLength, PassRequirement, Penalty, Period, Seal, Target, TimeBasedSchedule,
    TypingMode, UsageLimit,
};

/// One group of the list: its part name and the kind names in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub name: &'static str,
    pub kinds: Vec<&'static str>,
}

pub fn target_name(target: &Target) -> &'static str {
    match target {
        Target::SpecificApps { .. } => "specific_apps",
        Target::AllowOnlyApps { .. } => "allow_only_apps",
        Target::SpecificWebsites { .. } => "specific_websites",
        Target::TopicDetectedWebsites { .. } => "topic_detected_websites",
        Target::AllowOnlyWebsites { .. } => "allow_only_websites",
        Target::WholeDevice { .. } => "whole_device",
        Target::CustomWebsiteRule { .. } => "custom_website_rule",
    }
}

pub fn schedule_name(schedule: &TimeBasedSchedule) -> &'static str {
    match schedule {
        TimeBasedSchedule::AlwaysOnSchedule => "always_on",
        TimeBasedSchedule::OneTimeSchedule { .. } => "one_time",
        TimeBasedSchedule::RoutineSchedule { .. } => "routine",
        TimeBasedSchedule::PomodoroSchedule { .. } => "pomodoro",
    }
}

pub fn usage_name(limit: &UsageLimit) -> &'static str {
    match limit {
        UsageLimit::TimeLimit { .. } => "time_limit",
        UsageLimit::SessionLimit { .. } => "session_limit",
    }
}

pub fn seal_name(seal: &Seal) -> &'static str {
    match seal {
        Seal::NoSeal => "no_seal",
        Seal::CountdownSeal { .. } => "countdown",
        Seal::QueuedDelaySeal { .. } => "queued_delay",
        Seal::TypingSeal { .. } => "typing",
        Seal::TaskSeal { .. } => "task",
        Seal::EditWindowSeal { .. } => "edit_window",
        Seal::ActiveScheduleSeal { .. } => "active_schedule",
        Seal::PartnerPasswordSeal { .. } => "partner_password",
        Seal::RestartSeal => "restart",
        Seal::CustomVerifier { .. } => "custom_verifier",
    }
}

pub fn pass_name(pass: &Pass) -> &'static str {
    match pass {
        Pass::NoPass => "no_pass",
        Pass::EarnPass { .. } => "earn_pass",
    }
}

pub fn penalty_name(penalty: &Penalty) -> &'static str {
    match penalty {
        Penalty::ForceClosePenalty => "force_close",
        Penalty::ForceMinimize => "force_minimize",
    }
}

pub fn direction_name(direction: ChangeDirection) -> &'static str {
    match direction {
        ChangeDirection::Tighten => "tighten",
        ChangeDirection::Weaken => "weaken",
        ChangeDirection::Pause => "pause",
        ChangeDirection::Delete => "delete",
    }
}

pub fn decision_name(decision: EditDecision) -> &'static str {
    match decision {
        EditDecision::Allowed => "allowed",
        EditDecision::Blocked => "blocked",
        EditDecision::Queued => "queued",
    }
}

pub fn target_samples() -> Vec<Target> {
    vec![
        Target::SpecificApps { apps: vec![] },
        Target::AllowOnlyApps { allowed_apps: vec![] },
        Target::SpecificWebsites { sites: vec![] },
        Target::TopicDetectedWebsites { topics: vec![], policy_packs: vec![] },
        Target::AllowOnlyWebsites { allowed_sites: vec![], allowed_topics: vec![] },
        Target::WholeDevice { action: DeviceAction::LockScreen },
        Target::CustomWebsiteRule { text: String::new(), yes_description: None, no_description: None },
    ]
}

pub fn schedule_samples() -> Vec<TimeBasedSchedule> {
    vec![
        TimeBasedSchedule::AlwaysOnSchedule,
        TimeBasedSchedule::OneTimeSchedule { start_at: String::new(), end_at: String::new() },
        TimeBasedSchedule::RoutineSchedule { days: vec![], windows: vec![] },
        TimeBasedSchedule::PomodoroSchedule { work_minutes: 25, break_minutes: 5, cycles: 4, started_at: None },
    ]
}

pub fn usage_samples() -> Vec<UsageLimit> {
    vec![UsageLimit::TimeLimit { minutes: 30, period: Period::Daily, sharing: Default::default() }, UsageLimit::SessionLimit { max_sessions: 3, period: Period::Daily }]
}

/// One of every seal, in a fixed order.
pub fn seal_samples() -> Vec<Seal> {
    vec![
        Seal::NoSeal,
        Seal::CountdownSeal { wait_seconds: 600, unseal_requested_at: None },
        Seal::QueuedDelaySeal { delay_seconds: 600, pending_edits: vec![] },
        Seal::TypingSeal { mode: TypingMode::ExactText, length: 20 },
        Seal::TaskSeal { task_spec: "write one sentence".into() },
        Seal::EditWindowSeal { days: vec![], windows: vec![] },
        Seal::ActiveScheduleSeal { buffer_minutes: 5 },
        Seal::PartnerPasswordSeal { password_hash: String::new() },
        Seal::RestartSeal,
        Seal::CustomVerifier {
            spec: CustomVerifierSpec { addon_id: "sample".into(), sha256: String::new(), config: serde_json::Value::Null },
            fallback_seal: None,
        },
    ]
}

pub fn pass_samples() -> Vec<Pass> {
    vec![
        Pass::NoPass,
        Pass::EarnPass { requirement: PassRequirement::TypingPass, length: PassLength::RestOfDayPass, cap: PassCap::UnlimitedPasses },
    ]
}

pub fn penalty_samples() -> Vec<Penalty> {
    vec![Penalty::ForceClosePenalty, Penalty::ForceMinimize]
}

pub fn direction_samples() -> [ChangeDirection; 4] {
    [ChangeDirection::Tighten, ChangeDirection::Weaken, ChangeDirection::Pause, ChangeDirection::Delete]
}

pub fn decision_samples() -> [EditDecision; 3] {
    [EditDecision::Allowed, EditDecision::Blocked, EditDecision::Queued]
}

/// The whole list, one part per group, in a fixed order.
pub fn capability_list() -> Vec<Part> {
    vec![
        Part { name: "targets", kinds: target_samples().iter().map(target_name).collect() },
        Part { name: "schedules", kinds: schedule_samples().iter().map(schedule_name).collect() },
        Part { name: "usage", kinds: usage_samples().iter().map(usage_name).collect() },
        Part { name: "seals", kinds: seal_samples().iter().map(seal_name).collect() },
        Part { name: "passes", kinds: pass_samples().iter().map(pass_name).collect() },
        Part { name: "penalty", kinds: penalty_samples().iter().map(penalty_name).collect() },
        Part { name: "directions", kinds: direction_samples().into_iter().map(direction_name).collect() },
        Part { name: "decisions", kinds: decision_samples().into_iter().map(decision_name).collect() },
    ]
}

/// The canonical text of one part, one kind per line, used for its hash.
pub fn part_text(name: &str) -> String {
    let list = capability_list();
    let part = list.iter().find(|part| part.name == name);
    part.map(|part| part.kinds.join("\n")).unwrap_or_default()
}
