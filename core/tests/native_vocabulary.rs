use leko_core::models::{
    CustomVerifierSpec, DeviceAction, Pass, Penalty, Schedule, Seal, Target, TypingMode, Window,
};
use leko_core::TechnologyManagementRule;

fn sample(target: Target, penalty: Option<Penalty>) -> TechnologyManagementRule {
    TechnologyManagementRule {
        id: "rule-1".to_string(),
        name: "Study".to_string(),
        enabled: true,
        target,
        schedule: Schedule::default(),
        penalty,
        pass: Pass::default(),
        seal: Seal::default(),
        created_at: "2026-01-01T00:00:00Z".to_string(),
        updated_at: "2026-01-01T00:00:00Z".to_string(),
    }
}

#[test]
fn every_pillar_type_and_json_key_uses_the_canonical_names() {
    let targets = vec![
        Target::SpecificApps { apps: vec!["a".into()] },
        Target::AllowOnlyApps { allowed_apps: vec!["a".into()] },
        Target::SpecificWebsites { sites: vec!["site.test".into()] },
        Target::TopicDetectedWebsites {
            topics: vec!["study".into()],
            policy_packs: vec!["pack".into()],
        },
        Target::AllowOnlyWebsites {
            allowed_sites: vec!["site.test".into()],
            allowed_topics: vec!["study".into()],
        },
        Target::WholeDevice { action: DeviceAction::LockScreen },
    ];
    for target in targets {
        let rule = sample(target, Some(Penalty::ForceClosePenalty));
        let value = serde_json::to_value(&rule).unwrap();
        let object = value.as_object().unwrap();
        for key in [
            "id", "name", "enabled", "target", "schedule", "penalty", "pass", "seal",
            "created_at", "updated_at",
        ] {
            assert!(object.contains_key(key), "missing key {}", key);
        }
        let text = value.to_string();
        let legacy_words = [["Do", "or"], ["Lo", "ck"], ["Block", "Spec"], ["outside", "Hours"], ["every", "Open"], ["blocked", "_hours"]];
        for legacy in legacy_words.map(|parts| parts.concat()) {
            assert!(!text.contains(&legacy),"legacy name {} leaked", legacy);
        }
    }

    assert_eq!(serde_json::to_value(Penalty::ForceClosePenalty).unwrap(), "force_close_penalty");
    assert_eq!(serde_json::to_value(DeviceAction::Restart).unwrap(), "restart");
    assert_eq!(serde_json::to_value(Pass::NoPass).unwrap()["kind"], "no_pass");
    assert_eq!(serde_json::to_value(Seal::NoSeal).unwrap()["kind"], "no_seal");

    let spec = CustomVerifierSpec {
        addon_id: "checker".into(),
        sha256: "ab".repeat(32),
        config: serde_json::json!({"mode": "strict"}),
    };
    let seals = vec![
        Seal::CountdownSeal { wait_seconds: 30, unseal_requested_at: None },
        Seal::QueuedDelaySeal { delay_seconds: 60, pending_edits: vec![] },
        Seal::TypingSeal { mode: TypingMode::ExactText, length: 12 },
        Seal::TaskSeal { task_spec: "walk".into() },
        Seal::EditWindowSeal { days: vec![1], windows: vec![Window { start_minute: 60, end_minute: 120 }] },
        Seal::ActiveScheduleSeal { buffer_minutes: 15 },
        Seal::PartnerPasswordSeal { password_hash: "hash".into() },
        Seal::CustomVerifier { spec, fallback_seal: None },
    ];
    for seal in seals {
        let value = serde_json::to_value(&seal).unwrap();
        assert!(value.get("kind").is_some(), "seal variant lost its kind tag");
    }

    let original = sample(Target::SpecificApps { apps: vec!["a".into()] }, Some(Penalty::ForceClosePenalty));
    let bytes = serde_json::to_vec(&original).unwrap();
    let back: TechnologyManagementRule = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(back, original);
    let engagement = leko_core::models::Pass::EarnPass {
        requirement: leko_core::models::PassRequirement::EngagementPass {
            targets: vec!["kindle".into()],
            required_seconds: 120,
        },
        length: leko_core::models::PassLength::TimedPass { minutes: 10 },
        cap: leko_core::models::PassCap::UnlimitedPasses,
    };
    let pass_json = serde_json::to_value(&engagement).unwrap();
    assert_eq!(pass_json["kind"], "earn_pass");
    assert!(pass_json["requirement"]["engagement_pass"].is_object());
}

#[test]
fn whole_device_rejects_a_penalty_and_apps_and_sites_require_one() {
    let whole_with_penalty = sample(
        Target::WholeDevice { action: DeviceAction::Shutdown },
        Some(Penalty::ForceClosePenalty),
    );
    assert!(whole_with_penalty.validate().is_err());

    let whole = sample(Target::WholeDevice { action: DeviceAction::Logoff }, None);
    assert!(whole.validate().is_ok());

    let watched = vec![
        Target::SpecificApps { apps: vec!["a".into()] },
        Target::AllowOnlyApps { allowed_apps: vec!["a".into()] },
        Target::SpecificWebsites { sites: vec!["site.test".into()] },
        Target::TopicDetectedWebsites { topics: vec!["study".into()], policy_packs: vec![] },
        Target::AllowOnlyWebsites { allowed_sites: vec![], allowed_topics: vec!["study".into()] },
    ];
    for target in watched {
        assert!(sample(target.clone(), None).validate().is_err());
        assert!(sample(target, Some(Penalty::ForceClosePenalty)).validate().is_ok());
    }
}

/// AC-001: "every ladder type has a title case display name"
#[test]
fn every_ladder_type_has_a_title_case_display_name() {
    use leko_core::models::{pack_exempts, PassCap, PassLength, PassRequirement, Period, UsageLimit, POLICY_PACKS};
    let _ = pack_exempts;
    let spec = CustomVerifierSpec { addon_id: "c".into(), sha256: "ab".repeat(32), config: serde_json::json!({}) };
    let mut names: Vec<&str> = vec![
        DeviceAction::LockScreen.display_name(),
        DeviceAction::Logoff.display_name(),
        DeviceAction::Restart.display_name(),
        DeviceAction::Shutdown.display_name(),
        Penalty::ForceClosePenalty.display_name(),
        Pass::NoPass.display_name(),
        Pass::EarnPass { requirement: PassRequirement::TypingPass, length: PassLength::RestOfDayPass, cap: PassCap::UnlimitedPasses }.display_name(),
        PassRequirement::PhysicalPass.display_name(),
        PassRequirement::MentalPass.display_name(),
        PassRequirement::CountdownPass { wait_seconds: 5 }.display_name(),
        PassRequirement::TypingPass.display_name(),
        PassRequirement::CustomVerifier(spec.clone()).display_name(),
        PassRequirement::EngagementPass { targets: vec![], required_seconds: 1 }.display_name(),
        PassLength::TimedPass { minutes: 5 }.display_name(),
        PassLength::RestOfDayPass.display_name(),
        PassCap::LimitedPasses { max_per_window: 1 }.display_name(),
        PassCap::UnlimitedPasses.display_name(),
        UsageLimit::TimeLimit { minutes: 5, period: Period::Daily, sharing: Default::default() }.display_name(),
        UsageLimit::SessionLimit { max_sessions: 3, period: Period::Daily }.display_name(),
        Seal::NoSeal.display_name(),
        Seal::CountdownSeal { wait_seconds: 1, unseal_requested_at: None }.display_name(),
        Seal::QueuedDelaySeal { delay_seconds: 1, pending_edits: vec![] }.display_name(),
        Seal::TypingSeal { mode: TypingMode::ExactText, length: 1 }.display_name(),
        Seal::TaskSeal { task_spec: "t".into() }.display_name(),
        Seal::EditWindowSeal { days: vec![], windows: vec![] }.display_name(),
        Seal::ActiveScheduleSeal { buffer_minutes: 1 }.display_name(),
        Seal::PartnerPasswordSeal { password_hash: "h".into() }.display_name(),
        Seal::RestartSeal.display_name(),
        Seal::CustomVerifier { spec, fallback_seal: None }.display_name(),
        Target::SpecificApps { apps: vec![] }.display_name(),
        Target::AllowOnlyApps { allowed_apps: vec![] }.display_name(),
        Target::SpecificWebsites { sites: vec![] }.display_name(),
        Target::TopicDetectedWebsites { topics: vec![], policy_packs: vec![] }.display_name(),
        Target::AllowOnlyWebsites { allowed_sites: vec![], allowed_topics: vec![] }.display_name(),
        Target::WholeDevice { action: DeviceAction::LockScreen }.display_name(),
        Target::CustomWebsiteRule { text: "t".into(), yes_description: None, no_description: None }.display_name(),
        leko_core::models::TimeBasedSchedule::AlwaysOnSchedule.display_name(),
        leko_core::models::TimeBasedSchedule::OneTimeSchedule { start_at: "a".into(), end_at: "b".into() }.display_name(),
        leko_core::models::TimeBasedSchedule::RoutineSchedule { days: vec![], windows: vec![] }.display_name(),
        leko_core::models::TimeBasedSchedule::PomodoroSchedule { work_minutes: 25, break_minutes: 5, cycles: 4, started_at: None }.display_name(),
    ];
    assert_eq!(names.len(), 40);
    names.extend(POLICY_PACKS.iter().map(|p| p.display_name()));
    for name in &names {
        assert!(!name.is_empty() && !name.contains('_') && !name.contains('\u{2014}'), "{name}");
        for word in name.split(' ') {
            let first = word.chars().next().unwrap();
            assert!(first.is_uppercase() || word == "and","{name}: {word} is not Title Case");
        }
    }
    let mut unique = names[..40].to_vec();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), 40, "display names are distinct");
    // `spoken` is unchanged and stays lowercase.
    assert_eq!(leko_core::models::policy_pack("games").unwrap().spoken, "gaming");
    assert_eq!(leko_core::models::policy_pack("games").unwrap().display_name(), "Gaming");
    assert_eq!(leko_core::models::policy_pack("nsfw").unwrap().spoken, "adult content");
    println!("every ladder type has a title case display name: ok");
}

#[test]
fn no_planned_stubs_and_no_overridable_flags() {
    fn scan(directory: &std::path::Path, hits: &mut Vec<String>) {
        for entry in std::fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                scan(&path, hits);
            } else if path.extension().map(|value| value == "rs").unwrap_or(false) {
                let text = std::fs::read_to_string(&path).unwrap();
                for term in [
                    "CommunityLinkedApps",
                    "CommunityLinkedWebsites",
                    "shadow_mode",
                    // nsfw is now an ordinary pack (off by default); only an override switch stays banned.
                    "nsfw_override",
                    "allow_nsfw",
                ] {
                    if text.contains(term) {
                        hits.push(format!("{}:{}", path.display(), term));
                    }
                }
            }
        }
    }

    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut hits = Vec::new();
    scan(&root, &mut hits);
    assert!(hits.is_empty(), "planned stubs or flags found: {:?}", hits);
}

const OLD_FILE: &str = r#"{"version":1,"rules":[
{"id":"r-device","name":"Night","enabled":true,"target":{"kind":"whole_device","action":"lock"},
 "schedule":{"time_based":{"kind":"routine_schedule","days":[1,2,3],"windows":[{"start_minute":60,"end_minute":120}]},"usage_based":{"kind":"time_limit","minutes":30,"period":"daily"}},
 "penalty":null,"pass":{"kind":"earn_pass","requirement":"typing_pass","length":{"kind":"timed_pass","minutes":10},"cap":{"kind":"limited_passes","max_per_window":3}},
 "seal":{"kind":"queued_delay_seal","delay_seconds":60,"pending_edits":[{"key":"allow_pack","value":"news","requested_at":"2026-01-01T00:00:00Z","cancelled":false}]},
 "created_at":"2026-01-01T00:00:00Z","updated_at":"2026-01-01T00:00:00Z"}]}"#;

/// AC-001: "a rules file saved before the renames loads and saves the same keys"
#[test]
fn a_rules_file_saved_before_the_renames_loads_and_saves_the_same_keys() {
    let store = leko_core::store::NativeStore::from_bytes(OLD_FILE.as_bytes()).expect("the old file loads");
    assert_eq!(store.rules.len(), 1);
    let saved: serde_json::Value = serde_json::from_slice(&store.to_bytes().unwrap()).unwrap();
    let original: serde_json::Value = serde_json::from_str(OLD_FILE).unwrap();
    assert_eq!(saved, original, "saving wrote different keys or values");
    println!("a rules file saved before the renames loads and saves the same keys: ok");
}

/// AC-002: "a pending edit named allow pack or allow policy pack applies the same"
#[test]
fn a_pending_edit_named_allow_pack_or_allow_policy_pack_applies_the_same() {
    use leko_core::domain::{apply_due_queued_edits, change_pack, PackChange, PackMoment};
    use leko_core::Moment;
    let now = Moment::parse("2026-01-01T00:00:30Z", chrono_tz::UTC).unwrap();
    let later = Moment::parse("2026-01-01T00:02:00Z", chrono_tz::UTC).unwrap();
    let proof = leko_core::domain::SealProof::default();
    let at = PackMoment { moment: &now, proof: &proof, timestamp: "2026-01-01T00:00:30Z", rule_proofs: None };
    for key in ["allow_pack", "allow_policy_pack"] {
        let mut rules = Vec::new();
        change_pack(&mut rules, "games", PackChange::TurnOn, &at);
        let edit = leko_core::models::QueuedEdit {
            key: key.to_string(), value: "news".to_string(), requested_at: "2026-01-01T00:00:00Z".to_string(), cancelled: false,
        };
        rules[0].seal = Seal::QueuedDelaySeal { delay_seconds: 60, pending_edits: vec![edit] };
        let landed = apply_due_queued_edits(&mut rules, &later, "2026-01-01T00:02:00Z");
        assert_eq!(landed.len(), 1, "{key} edit was dropped");
        assert!(rules.iter().any(|rule| rule.id == "pack-news" && rule.enabled), "{key} did not turn the pack on");
    }
    let mut rules = vec![sample(Target::SpecificApps { apps: vec!["a".into()] }, None)];
    rules[0].seal = Seal::QueuedDelaySeal { delay_seconds: 60, pending_edits: vec![] };
    assert_eq!(leko_core::models::ALLOW_PACK_KEY, "allow_pack", "new edits are written as allow_pack");
    println!("a pending edit named allow pack or allow policy pack applies the same: ok");
}

/// AC-003: "lock screen keeps its stored spelling"
#[test]
fn lock_screen_keeps_its_stored_spelling() {
    assert_eq!(serde_json::to_string(&DeviceAction::LockScreen).unwrap(), "\"lock\"");
    assert_eq!(serde_json::from_str::<DeviceAction>("\"lock\"").unwrap(), DeviceAction::LockScreen);
    assert_eq!(DeviceAction::LockScreen.display_name(), "Lock Screen");
    let rule = sample(Target::WholeDevice { action: DeviceAction::LockScreen }, None);
    let value = serde_json::to_value(&rule).unwrap();
    assert_eq!(value["target"]["action"], "lock");
    println!("lock screen keeps its stored spelling: ok");
}
