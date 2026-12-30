//! What the page shows about each drawn rule: the parts that are not supported, whether the
//! blocker has it, and the time or sessions left. The numbers come from the same calculation as
//! `leko status`; nothing here changes a file.

use std::collections::BTreeMap;
use std::path::Path;

use leko_core::app_catalog::InstalledApp;
use leko_core::countdowns::rule_countdowns;
use leko_core::domain::usage_eval::budget_status;
use leko_core::domain::{decide_tracked, start_pomodoro, DecisionReason, PomodoroStart};
use leko_core::models::{TimeBasedSchedule, UsageLimit};
use leko_core::seal_gate::gated_change::load_rules;
use leko_core::services::limit_sharing::{is_separate, spent_sites};
use leko_core::services::{domain_state, domain_usage, pass_state, usage_state, PassStateFile, UsageStateFile};
use leko_core::{Moment, TechnologyManagementRule};
use serde::Serialize;

use crate::rule_publishing::{bare, linked_rule};
use crate::rule_translation::{translate, Around, Missing, Part};
use crate::workspace_file::WorkspaceFile;

/// One line such as "Time left before blocking 12 min" or "Sessions left 2 of 3".
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Timer {
    pub what: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seconds: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct RuleState {
    pub missing: Vec<Missing>,
    pub enforced: bool,
    /// The drawing differs from what the blocker has.
    pub changed: bool,
    pub line: String,
    pub timers: Vec<Timer>,
    /// A Pomodoro session can be started now.
    pub session: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Report {
    /// Every drawn rule the blocker has, in all spaces.
    pub enforced: Vec<String>,
    pub rules: BTreeMap<String, RuleState>,
}

/// A drawn rule as the page asks about it.
#[derive(Clone, Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Drawn {
    pub uid: String,
    pub parts: Vec<Part>,
}

/// Which drawn rules the blocker has now.
pub fn enforced(canvas: &WorkspaceFile, rules_path: &Path) -> Result<Vec<String>, String> {
    let store = load_rules(rules_path)?;
    Ok(canvas.links().keys().filter(|uid| linked_rule(canvas, &store, uid).is_some()).cloned().collect())
}

/// The state of every rule the page asks about.
pub fn report(drawn: &[Drawn], canvas: &WorkspaceFile, rules_path: &Path, apps: &[InstalledApp], moment: &Moment) -> Result<Report, String> {
    let store = load_rules(rules_path)?;
    let usage = usage_state::load(&usage_state::state_path(rules_path)).unwrap_or_default();
    let passes = pass_state::load(&pass_state::state_path(rules_path)).unwrap_or_default();
    let mut rules = BTreeMap::new();
    for Drawn { uid, parts } in drawn {
        let mut state = match linked_rule(canvas, &store, uid) {
            Some((_, rule)) => live(rule, &usage, &passes, moment),
            None => RuleState::default(),
        };
        state.changed = state.enforced && canvas.links().get(uid).is_some_and(|link| link.parts != bare(parts));
        // The version the blocker already has needs no second look: it was read when it was saved.
        if !state.enforced || state.changed {
            state.missing = translate(parts, &Around { apps, moment }).missing;
        }
        rules.insert(uid.clone(), state);
    }
    Ok(Report { enforced: enforced(canvas, rules_path)?, rules })
}

/// The state of a rule the blocker has.
pub fn live(rule: &TechnologyManagementRule, usage: &UsageStateFile, passes: &PassStateFile, moment: &Moment) -> RuleState {
    let (used, active_seconds, session_open) = domain_usage(usage, &rule.id);
    let pass = domain_state(passes, &rule.id);
    let separate = is_separate(rule);
    let reason = decide_tracked(rule, moment, &used, session_open, &pass).reason;
    let pomodoro = matches!(rule.schedule.time_based, TimeBasedSchedule::PomodoroSchedule { .. });
    let idle = pomodoro && matches!(start_pomodoro(&rule.schedule.time_based, moment), PomodoroStart::Started(_));
    let limit = rule.schedule.usage_based.as_ref();
    let line = match reason {
        DecisionReason::Disabled => "Leko has this rule, but it is turned off.".to_string(),
        DecisionReason::OutsideSchedule if idle => "Leko has this rule. It starts when you start a session.".to_string(),
        DecisionReason::OutsideSchedule if pomodoro => "Leko has this rule. You are on a break.".to_string(),
        DecisionReason::OutsideSchedule => "Leko has this rule. It is outside its schedule right now.".to_string(),
        DecisionReason::PassActive => "Leko has this rule. A pass pauses it right now.".to_string(),
        DecisionReason::NoPenalty => "Leko has this rule, but it has no penalty.".to_string(),
        DecisionReason::UsageWithinBudget | DecisionReason::Enforced if separate => match spent_sites(rule, usage, &pass, moment) {
            spent if spent.is_empty() => "Leko has this rule. No website has used up its time.".to_string(),
            spent => format!("Leko applies this rule now to {}.", spent.join(", ")),
        },
        DecisionReason::UsageWithinBudget => "Leko has this rule. Your limit isn’t used up.".to_string(),
        DecisionReason::Enforced => "Leko applies this rule now.".to_string(),
    };

    let mut timers: Vec<Timer> = rule_countdowns(rule, usage, passes, moment)
        .into_iter()
        // Separate websites each have their own counter, so one shared number would be wrong.
        .filter(|item| !(separate && item.kind == "Time Limit"))
        .map(|item| Timer { what: words(&item.kind, &item.transition).to_string(), seconds: Some(item.remaining_seconds), text: None })
        .collect();
    let counts = !matches!(reason, DecisionReason::Disabled | DecisionReason::OutsideSchedule | DecisionReason::PassActive);
    if let Some(UsageLimit::SessionLimit { .. }) = limit.filter(|_| counts) {
        let status = budget_status(limit, &used, active_seconds, session_open, moment);
        if let Some((left, all)) = status.and_then(|status| status.remaining_sessions.zip(status.max_sessions)) {
            timers.push(Timer { what: "Sessions left".to_string(), seconds: None, text: Some(format!("{left} of {all}")) });
        }
    }
    RuleState { enforced: true, line, timers, session: rule.enabled && idle, ..RuleState::default() }
}

/// Plain words for one countdown of the shared calculation.
fn words(kind: &str, transition: &str) -> &'static str {
    match (kind, transition) {
        (_, "Exhausts") => "Time left before blocking",
        (_, "Expires") => "Pass ends in",
        (_, "Earns") => "Pass earned in",
        (_, "Matures") => "Waiting change lands in",
        (_, "Starts") => "Starts in",
        _ => "Ends in",
    }
}
