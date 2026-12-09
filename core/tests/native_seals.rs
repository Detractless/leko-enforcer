use chrono_tz::UTC;
use leko_core::domain::{
    allow_edit, direction_of, queued_edits_due, seal_satisfied, ChangeDirection, EditDecision,
    ProposedEdit, SealProof,
};
use leko_core::models::{
    CustomVerifierSpec, Pass, PassCap, PassLength, PassRequirement, Penalty, QueuedEdit, Schedule,
    Seal, Target, TechnologyManagementRule, TimeBasedSchedule, TypingMode, Window,
};
use leko_core::Moment;

fn sealed(seal: Seal) -> TechnologyManagementRule {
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

fn edit(direction: ChangeDirection) -> ProposedEdit {
    ProposedEdit { field: "penalty".into(), direction }
}

#[test]
fn tightening_lands_now_and_weakening_waits_for_the_seal() {
    let moment = Moment::parse("2026-01-01T00:00:30Z", UTC).unwrap();
    let proof = SealProof::default();
    let rule = sealed(Seal::CountdownSeal {
        wait_seconds: 60,
        unseal_requested_at: None,
    });

    assert_eq!(
        allow_edit(&rule, &edit(ChangeDirection::Tighten), &moment, &proof),
        EditDecision::Allowed
    );
    assert_eq!(
        allow_edit(&rule, &edit(ChangeDirection::Weaken), &moment, &proof),
        EditDecision::Blocked
    );
    assert_eq!(
        allow_edit(&rule, &edit(ChangeDirection::Pause), &moment, &proof),
        EditDecision::Blocked
    );
    assert_eq!(
        allow_edit(&rule, &edit(ChangeDirection::Delete), &moment, &proof),
        EditDecision::Blocked
    );

    let satisfied = sealed(Seal::CountdownSeal {
        wait_seconds: 60,
        unseal_requested_at: Some("2026-01-01T00:00:00Z".into()),
    });
    let later = Moment::parse("2026-01-01T00:01:00Z", UTC).unwrap();
    assert_eq!(
        allow_edit(&satisfied, &edit(ChangeDirection::Weaken), &later, &proof),
        EditDecision::Blocked,
        "the rule's own request time is never trusted"
    );
    let counted = SealProof { countdown_ok: true, ..SealProof::default() };
    assert_eq!(
        allow_edit(&satisfied, &edit(ChangeDirection::Weaken), &later, &counted),
        EditDecision::Allowed
    );

    let queued = sealed(Seal::QueuedDelaySeal {
        delay_seconds: 60,
        pending_edits: vec![],
    });
    assert_eq!(
        allow_edit(&queued, &edit(ChangeDirection::Weaken), &moment, &proof),
        EditDecision::Queued
    );
}

fn earn(requirement: PassRequirement, length: PassLength, cap: PassCap) -> Pass {
    Pass::EarnPass { requirement, length, cap }
}

#[test]
fn change_direction_is_tighten_only_for_strictly_stricter_changes() {
    use ChangeDirection::{Pause, Tighten, Weaken};
    let countdown = Seal::CountdownSeal { wait_seconds: 3600, unseal_requested_at: None };
    let old = sealed(countdown.clone());
    let with = |change: &dyn Fn(&mut TechnologyManagementRule)| {
        let mut new = old.clone();
        change(&mut new);
        new
    };
    let off = with(&|rule| rule.enabled = false);
    let bare = sealed(Seal::NoSeal);
    let no_penalty = with(&|rule| rule.penalty = None);
    let wait = PassRequirement::CountdownPass { wait_seconds: 60 };
    let minutes = PassLength::TimedPass { minutes: 5 };
    let limited = |max| PassCap::LimitedPasses { max_per_window: max };
    let pass_of = |pass: Pass| TechnologyManagementRule { pass, ..old.clone() };

    let tightening = [
        (off.clone(), old.clone(), "turning the rule on"),
        (old.clone(), with(&|rule| rule.name = "Deep Study".into()), "renaming"),
        (old.clone(), with(&|rule| rule.updated_at = "2027-01-01T00:00:00Z".into()), "updated_at"),
        (old.clone(), old.clone(), "no change"),
        (no_penalty.clone(), old.clone(), "adding a penalty"),
        (bare.clone(), old.clone(), "sealing an unsealed rule"),
        (pass_of(earn(wait.clone(), minutes.clone(), limited(3))),
         pass_of(earn(wait.clone(), minutes.clone(), limited(2))), "a lower pass cap"),
        (pass_of(earn(wait.clone(), minutes.clone(), PassCap::UnlimitedPasses)),
         pass_of(earn(wait.clone(), minutes.clone(), limited(4))), "unlimited to limited"),
    ];
    for (before, after, label) in tightening {
        assert_eq!(direction_of(&before, &after), Tighten, "{}", label);
    }

    assert_eq!(direction_of(&old, &off), Pause, "turning the rule off");
    let weakening = [
        (old.clone(), no_penalty.clone(), "penalty removed"),
        (old.clone(), with(&|rule| rule.seal = Seal::NoSeal), "seal removed"),
        (old.clone(), with(&|rule| rule.seal = Seal::CountdownSeal { wait_seconds: 60, unseal_requested_at: None }), "seal shortened"),
        (old.clone(), with(&|rule| rule.seal = Seal::TaskSeal { task_spec: "walk".into() }), "seal replaced"),
        (old.clone(), with(&|rule| rule.seal = Seal::CountdownSeal { wait_seconds: 3600, unseal_requested_at: Some("2026-01-01T00:00:00Z".into()) }), "unseal requested"),
        (old.clone(), with(&|rule| rule.target = Target::SpecificApps { apps: vec!["a".into(), "b".into()] }), "target"),
        (old.clone(), with(&|rule| rule.schedule.time_based = TimeBasedSchedule::RoutineSchedule { days: vec![1], windows: vec![Window { start_minute: 0, end_minute: 60 }] }), "schedule"),
        (old.clone(), with(&|rule| rule.id = "rule-2".into()), "id"),
        (old.clone(), with(&|rule| rule.created_at = "2025-01-01T00:00:00Z".into()), "created_at"),
        (pass_of(Pass::NoPass), pass_of(earn(wait.clone(), minutes.clone(), limited(1))), "a pass added"),
        (pass_of(earn(wait.clone(), minutes.clone(), limited(2))),
         pass_of(earn(wait.clone(), minutes.clone(), limited(3))), "a higher pass cap"),
        (pass_of(earn(wait.clone(), minutes.clone(), limited(2))),
         pass_of(earn(wait.clone(), minutes.clone(), PassCap::UnlimitedPasses)), "limited to unlimited"),
        (pass_of(earn(wait.clone(), minutes.clone(), limited(3))),
         pass_of(earn(PassRequirement::MentalPass, minutes.clone(), limited(2))), "requirement changed"),
        (pass_of(earn(wait.clone(), minutes.clone(), limited(3))),
         pass_of(earn(wait.clone(), PassLength::RestOfDayPass, limited(2))), "length changed"),
        (old.clone(), with(&|rule| { rule.enabled = false; rule.seal = Seal::NoSeal; }), "off and unsealed"),
    ];
    for (before, after, label) in weakening {
        assert_eq!(direction_of(&before, &after), Weaken, "{}", label);
    }
    let sealed_and_off = TechnologyManagementRule { enabled: false, ..old.clone() };
    assert_eq!(direction_of(&bare, &sealed_and_off), Pause, "sealing while turning off");
}

#[test]
fn each_seal_declaration_matches_and_a_queued_edit_can_be_cancelled() {
    let spec = CustomVerifierSpec {
        addon_id: "checker".into(),
        sha256: "ab".repeat(32),
        config: serde_json::json!({}),
    };
    let seals = vec![
        Seal::NoSeal,
        Seal::CountdownSeal { wait_seconds: 30, unseal_requested_at: None },
        Seal::QueuedDelaySeal { delay_seconds: 60, pending_edits: vec![] },
        Seal::TypingSeal { mode: TypingMode::RandomText, length: 10 },
        Seal::TaskSeal { task_spec: "walk".into() },
        Seal::EditWindowSeal { days: vec![1], windows: vec![Window { start_minute: 0, end_minute: 60 }] },
        Seal::ActiveScheduleSeal { buffer_minutes: 15 },
        Seal::PartnerPasswordSeal { password_hash: "hash".into() },
        Seal::CustomVerifier { spec: spec.clone(), fallback_seal: None },
    ];
    for seal in seals {
        let value = serde_json::to_value(&seal).unwrap();
        assert!(value.get("kind").is_some());
    }

    let moment = Moment::parse("2026-01-01T00:01:00Z", UTC).unwrap();
    let pending = QueuedEdit {
        key: "name".into(),
        value: "New name".into(),
        requested_at: "2026-01-01T00:00:00Z".into(),
        cancelled: false,
    };
    let seal = Seal::QueuedDelaySeal { delay_seconds: 60, pending_edits: vec![pending.clone()] };
    assert_eq!(queued_edits_due(&seal, &moment).len(), 1);

    let cancelled = Seal::QueuedDelaySeal {
        delay_seconds: 60,
        pending_edits: vec![QueuedEdit { cancelled: true, ..pending }],
    };
    assert!(queued_edits_due(&cancelled, &moment).is_empty());
    assert!(!seal_satisfied(&cancelled, &moment, &SealProof::default()));

    let no_fallback = Seal::CustomVerifier { spec: spec.clone(), fallback_seal: None };
    assert!(!seal_satisfied(&no_fallback, &moment, &SealProof::default()));
    let fallback = Seal::CustomVerifier { spec, fallback_seal: Some(Box::new(Seal::NoSeal)) };
    assert!(seal_satisfied(&fallback, &moment, &SealProof::default()));
    let with_proof = SealProof { verifier_satisfied: true, ..SealProof::default() };
    assert!(seal_satisfied(&no_fallback, &moment, &with_proof));
}

#[test]
fn pack_edits_obey_seals_and_allow_packs_cannot_weaken_a_sealed_block_pack() {
    use leko_core::domain::{change_pack, PackChange, PackMoment, PackOutcome};
    let moment = Moment::parse("2026-01-01T00:00:30Z", UTC).unwrap();
    let proof = SealProof::default();
    let at = PackMoment { moment: &moment, proof: &proof, timestamp: "2026-01-01T00:00:30Z", rule_proofs: None };
    let countdown = || Seal::CountdownSeal { wait_seconds: 60, unseal_requested_at: None };
    let mut rules = vec![sealed(Seal::NoSeal)];

    assert_eq!(change_pack(&mut rules, "games", PackChange::TurnOn, &at), PackOutcome::TurnedOn);
    assert_eq!(change_pack(&mut rules, "games", PackChange::TurnOn, &at), PackOutcome::AlreadyOn);
    assert_eq!(rules.len(), 2);
    for id in ["short_video", "gaming"] {
        let before = rules.clone();
        assert_eq!(change_pack(&mut rules, id, PackChange::TurnOff, &at), PackOutcome::Unknown);
        assert_eq!(change_pack(&mut rules, id, PackChange::TurnOn, &at), PackOutcome::Unknown);
        assert_eq!(rules, before, "{id} changed the rules");
    }

    rules[1].seal = countdown();
    let before = rules.clone();
    assert_eq!(change_pack(&mut rules, "games", PackChange::TurnOff, &at), PackOutcome::Blocked { by: "games".into() });
    assert_eq!(change_pack(&mut rules, "games", PackChange::Remove, &at), PackOutcome::Blocked { by: "games".into() });
    assert_eq!(change_pack(&mut rules, "education", PackChange::TurnOn, &at), PackOutcome::Blocked { by: "games".into() });
    assert_eq!(rules, before, "a sealed gaming pack must stay on and education must stay off");
    assert_eq!(change_pack(&mut rules, "email", PackChange::TurnOn, &at), PackOutcome::TurnedOn, "email exempts only social media");
    assert_eq!(change_pack(&mut rules, "email", PackChange::TurnOff, &at), PackOutcome::TurnedOff, "allow off is instant");

    rules[1].seal = Seal::QueuedDelaySeal { delay_seconds: 60, pending_edits: vec![] };
    assert_eq!(change_pack(&mut rules, "news", PackChange::TurnOn, &at), PackOutcome::Queued { by: "games".into() });
    assert!(rules.iter().all(|rule| rule.id != "pack-news"), "a queued allow pack is not on yet");
    let Seal::QueuedDelaySeal { pending_edits, .. } = &rules[1].seal else { panic!() };
    assert_eq!((pending_edits[0].key.as_str(), pending_edits[0].value.as_str()), ("allow_pack", "news"));
    let later = Moment::parse("2026-01-01T00:02:00Z", UTC).unwrap();
    let landed = leko_core::domain::apply_due_queued_edits(&mut rules, &later, "2026-01-01T00:02:00Z");
    assert_eq!(landed.len(), 1, "the enforcer tick lands the queued allow pack once due");
    assert!(rules.iter().any(|rule| rule.id == "pack-news" && rule.enabled));

    rules[1].seal = Seal::QueuedDelaySeal { delay_seconds: 60, pending_edits: vec![] };
    assert_eq!(change_pack(&mut rules, "games", PackChange::TurnOff, &at), PackOutcome::Queued { by: "games".into() });
    assert!(rules[1].enabled);

    rules[1].seal = Seal::NoSeal;
    assert_eq!(change_pack(&mut rules, "games", PackChange::TurnOff, &at), PackOutcome::TurnedOff);
    assert_eq!(change_pack(&mut rules, "games", PackChange::TurnOff, &at), PackOutcome::AlreadyOff);
    rules[1].seal = countdown();
    assert_eq!(change_pack(&mut rules, "work", PackChange::TurnOn, &at), PackOutcome::TurnedOn, "a disabled block pack holds nothing back");
    assert_eq!(change_pack(&mut rules, "games", PackChange::TurnOn, &at), PackOutcome::TurnedOn, "turning a block pack on is a tighten");
    assert_eq!(change_pack(&mut rules, "games", PackChange::Remove, &at), PackOutcome::Blocked { by: "games".into() });
    assert_eq!(change_pack(&mut rules, "work", PackChange::Remove, &at), PackOutcome::Removed);
    assert_eq!(change_pack(&mut rules, "coding", PackChange::Remove, &at), PackOutcome::NotPresent);
}

#[test]
fn a_sealed_nsfw_or_streaming_pack_cannot_be_turned_off() {
    use leko_core::domain::{change_pack, PackChange, PackMoment, PackOutcome};
    let moment = Moment::parse("2026-01-01T00:00:30Z", UTC).unwrap();
    let proof = SealProof::default();
    let at = PackMoment { moment: &moment, proof: &proof, timestamp: "2026-01-01T00:00:30Z", rule_proofs: None };
    for id in ["nsfw", "streaming"] {
        let mut rules = Vec::new();
        assert_eq!(change_pack(&mut rules, id, PackChange::TurnOn, &at), PackOutcome::TurnedOn);
        assert_eq!(change_pack(&mut rules, id, PackChange::TurnOn, &at), PackOutcome::AlreadyOn);
        assert_eq!(rules.len(), 1, "a second enable must not add a duplicate");
        assert_eq!(rules[0].seal, Seal::NoSeal, "packs start without a seal");
        rules[0].seal = Seal::CountdownSeal { wait_seconds: 60, unseal_requested_at: None };
        let before = rules.clone();
        assert_eq!(change_pack(&mut rules, id, PackChange::TurnOff, &at), PackOutcome::Blocked { by: id.into() });
        assert_eq!(change_pack(&mut rules, id, PackChange::Remove, &at), PackOutcome::Blocked { by: id.into() });
        assert_eq!(rules, before, "{id} stayed on during the seal");
        rules[0].seal = Seal::NoSeal;
        assert_eq!(change_pack(&mut rules, id, PackChange::TurnOff, &at), PackOutcome::TurnedOff, "no seal, no block");
    }
    let mut rules = Vec::new();
    change_pack(&mut rules, "games", PackChange::TurnOn, &at);
    assert_eq!(rules[0].seal, Seal::NoSeal, "other packs keep no seal");
}
