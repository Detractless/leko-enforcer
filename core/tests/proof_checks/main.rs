//! Real seal and pass proof checks: every unlock comes from a check Leko runs itself.

mod clock_mark;
mod delays;
mod password;
mod proof_state;
mod restart;
mod typing;
mod windows;

use std::path::PathBuf;

use chrono_tz::{Tz, UTC};
use leko_core::domain::{ChangeDirection, ProofNow, ProposedEdit};
use leko_core::models::{Pass, Penalty, Schedule, Seal, Target, TechnologyManagementRule};
use leko_core::Moment;

pub fn sealed(seal: Seal) -> TechnologyManagementRule {
    TechnologyManagementRule {
        id: "rule-1".into(),
        name: "Study".into(),
        enabled: true,
        target: Target::SpecificApps { apps: vec!["a".into()] },
        schedule: Schedule::default(),
        penalty: Some(Penalty::ForceClosePenalty),
        pass: Pass::default(),
        seal,
        created_at: "2026-01-01T00:00:00Z".into(),
        updated_at: "2026-01-01T00:00:00Z".into(),
    }
}

pub fn weaken() -> ProposedEdit {
    ProposedEdit { field: "penalty".into(), direction: ChangeDirection::Weaken }
}

pub fn at(text: &str) -> Moment {
    Moment::parse(text, UTC).unwrap()
}

pub fn at_in(text: &str, zone: Tz) -> Moment {
    Moment::parse(text, zone).unwrap()
}

pub fn proof_now(text: &str, uptime_seconds: u64, boot: &str) -> ProofNow {
    ProofNow { moment: at(text), uptime_ms: uptime_seconds * 1000, boot: boot.to_string() }
}

pub fn temp_dir(label: &str) -> PathBuf {
    let directory = std::env::temp_dir().join(format!("leko-proofs-{}-{}", std::process::id(), label));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();
    directory
}
