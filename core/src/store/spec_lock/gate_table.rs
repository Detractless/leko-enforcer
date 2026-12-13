//! The edit gate as a table: 4 directions by 10 seals by proof met or not met, 80 rows. Every
//! row is computed by calling `allow_edit`, so the table cannot drift from the real gate.

use chrono_tz::Tz;

use crate::clock::Moment;
use crate::domain::{allow_edit, ChangeDirection, EditDecision, ProposedEdit, SealProof};
use crate::models::{Schedule, Seal, Target, TechnologyManagementRule, TimeBasedSchedule, Window};

use super::kinds::{decision_name, direction_name, direction_samples, seal_name, seal_samples};

pub const ROW_COUNT: usize = 80;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GateRow {
    pub direction: ChangeDirection,
    pub seal: &'static str,
    pub met: bool,
    pub decision: EditDecision,
}

impl GateRow {
    pub fn line(&self) -> String {
        format!("{} {} {} {}", direction_name(self.direction), self.seal, if self.met { "met" } else { "unmet" }, decision_name(self.decision))
    }
}

fn now() -> Moment {
    Moment::parse("2026-12-10T14:42:00Z", Tz::UTC).expect("the fixed moment parses")
}

/// A seal whose own condition is met (or not) at `now`, apart from the proof flags.
fn seal_for(seal: Seal, met: bool) -> Seal {
    match seal {
        Seal::EditWindowSeal { .. } if met => Seal::EditWindowSeal {
            days: vec![0, 1, 2, 3, 4, 5, 6],
            windows: vec![Window { start_minute: 0, end_minute: 1_440 }],
        },
        other => other,
    }
}

/// An active-schedule seal is met when the rule schedule ended long ago, unmet when always on.
fn schedule_for(met: bool) -> Schedule {
    let time_based = if met {
        TimeBasedSchedule::OneTimeSchedule { start_at: "2020-01-01T00:00:00Z".into(), end_at: "2020-01-02T00:00:00Z".into() }
    } else {
        TimeBasedSchedule::AlwaysOnSchedule
    };
    Schedule { time_based, usage_based: None }
}

fn rule_with(seal: Seal, met: bool) -> TechnologyManagementRule {
    TechnologyManagementRule {
        id: "gate-sample".into(),
        name: "Gate sample".into(),
        enabled: true,
        target: Target::SpecificWebsites { sites: vec![] },
        schedule: schedule_for(met),
        penalty: Some(crate::models::Penalty::ForceClosePenalty),
        pass: crate::models::Pass::NoPass,
        seal,
        created_at: "2026-12-10T00:00:00Z".into(),
        updated_at: "2026-12-10T00:00:00Z".into(),
    }
}

fn proof(met: bool) -> SealProof {
    SealProof {
        typing_ok: met,
        task_ok: met,
        password_ok: met,
        verifier_satisfied: met,
        countdown_ok: met,
        restart_ok: met,
        schedule_clear: false,
    }
}

/// The 80 rows, in direction, then seal, then unmet-before-met order.
pub fn gate_rows() -> Vec<GateRow> {
    let moment = now();
    let mut rows = Vec::new();
    for direction in direction_samples() {
        for seal in seal_samples() {
            for met in [false, true] {
                let seal = seal_for(seal.clone(), met);
                let name = seal_name(&seal);
                let rule = rule_with(seal, met);
                let edit = ProposedEdit { field: "sample".into(), direction };
                let decision = allow_edit(&rule, &edit, &moment, &proof(met));
                rows.push(GateRow { direction, seal: name, met, decision });
            }
        }
    }
    rows
}

/// The canonical text of the table, one row per line, used for its hash.
pub fn gate_text() -> String {
    gate_rows().iter().map(GateRow::line).collect::<Vec<_>>().join("\n")
}
