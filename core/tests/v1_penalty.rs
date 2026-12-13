use chrono_tz::UTC;
use leko_core::clock::Moment;
use leko_core::domain::{allow_edit, direction_of, ChangeDirection, EditDecision, ProposedEdit, SealProof};
use leko_core::models::{Penalty, Schedule, Seal, Target, TechnologyManagementRule};

fn rule_with(penalty: Penalty) -> TechnologyManagementRule {
    TechnologyManagementRule {
        id: "rule-001".into(),
        name: "Study".into(),
        enabled: true,
        target: Target::SpecificApps { apps: vec!["com.example.Game".into()] },
        schedule: Schedule::default(),
        penalty: Some(penalty),
        pass: Default::default(),
        seal: Seal::CountdownSeal { wait_seconds: 3600, unseal_requested_at: None },
        created_at: "2026-01-01T00:00:00Z".into(),
        updated_at: "2026-01-01T00:00:00Z".into(),
    }
}

fn proposed(old: &TechnologyManagementRule, new: &TechnologyManagementRule) -> ProposedEdit {
    ProposedEdit { field: "penalty".into(), direction: direction_of(old, new) }
}

/// AC-001: "the Penalty enum has exactly Force Close (default) and Force Minimize with canonical names"
#[test]
fn the_penalty_enum_has_close_and_minimize_with_default_close() {
    assert_eq!(Penalty::default(), Penalty::ForceClosePenalty);
    assert_eq!(Penalty::ForceClosePenalty.display_name(), "Force Close Penalty");
    assert_eq!(Penalty::ForceMinimize.display_name(), "Force Minimize Penalty");
    // An exhaustive match with no catch-all: a third variant stops this test from compiling.
    for penalty in [Penalty::ForceClosePenalty, Penalty::ForceMinimize] {
        let json = serde_json::to_string(&penalty).unwrap();
        let back: Penalty = serde_json::from_str(&json).unwrap();
        assert_eq!(back, penalty);
        match penalty {
            Penalty::ForceClosePenalty => assert_eq!(json, "\"force_close_penalty\""),
            Penalty::ForceMinimize => assert_eq!(json, "\"force_minimize\""),
        }
    }
    assert!(serde_json::from_str::<Penalty>("\"force_delete\"").is_err());
}

/// AC-002: "on a sealed rule Minimize to Close is tightening and Close to Minimize is blocked"
#[test]
fn minimize_upgrades_to_close_but_close_downgrade_is_blocked() {
    let moment = Moment::parse("2026-01-01T00:00:30Z", UTC).unwrap();
    let proof = SealProof::default();
    let close = rule_with(Penalty::ForceClosePenalty);
    let minimize = rule_with(Penalty::ForceMinimize);

    let upgrade = proposed(&minimize, &close);
    assert_eq!(upgrade.direction, ChangeDirection::Tighten);
    assert_eq!(allow_edit(&minimize, &upgrade, &moment, &proof), EditDecision::Allowed);

    let downgrade = proposed(&close, &minimize);
    assert_eq!(downgrade.direction, ChangeDirection::Weaken);
    assert_eq!(allow_edit(&close, &downgrade, &moment, &proof), EditDecision::Blocked);

    // Fail closed: removing the penalty from a sealed rule is a weakening too.
    let mut stripped = close.clone();
    stripped.penalty = None;
    let removal = proposed(&close, &stripped);
    assert_eq!(allow_edit(&close, &removal, &moment, &proof), EditDecision::Blocked);

    // Same penalty on both sides changes nothing.
    assert_eq!(direction_of(&close, &close.clone()), ChangeDirection::Tighten);
}
