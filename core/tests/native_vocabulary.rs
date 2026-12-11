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
        Target::WholeDevice { action: DeviceAction::Lock },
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
        for legacy in ["Door", "Lock", "BlockSpec", "outsideHours", "everyOpen", "blocked_hours"] {
            assert!(!text.contains(legacy), "legacy name {} leaked", legacy);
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
        DeviceAction::Lock.display_name(),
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
        UsageLimit::TimeLimit { minutes: 5, period: Period::Daily }.display_name(),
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
        Target::WholeDevice { action: DeviceAction::Lock }.display_name(),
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

#[test]
fn policy_pack_catalog_has_the_fifteen_packs_spoken_names_and_exemption_map() {
    use leko_core::models::{pack_exempts, policy_pack, PackKind, POLICY_PACKS};
    const HARD_SAFETY: [&str; 2] = ["nsfw", "streaming"];
    let block: Vec<(&str, &str)> = POLICY_PACKS.iter().filter(|p| p.kind == PackKind::Block).map(|p| (p.id, p.spoken)).collect();
    assert_eq!(
        block,
        vec![
            ("games", "gaming"),
            ("gambling", "gambling"),
            ("music", "music"),
            ("shopping", "shopping"),
            ("food_delivery", "food delivery"),
            ("coding", "coding"),
            ("social_media", "social media"),
            ("ai_chatbots", "AI chatbot"),
            ("manga_comics", "manga and comics"),
            ("nsfw", "adult content"),
            ("streaming", "streaming"),
        ]
    );
    let allow: Vec<(&str, &str, Vec<&str>)> =
        POLICY_PACKS.iter().filter(|p| p.kind == PackKind::Allow).map(|p| (p.id, p.spoken, p.exempts.to_vec())).collect();
    assert_eq!(
        allow,
        vec![
            ("email", "email", vec!["social_media"]),
            ("news", "news", vec!["manga_comics", "games", "music", "shopping"]),
            ("work", "work", vec!["ai_chatbots", "coding", "games", "music", "shopping", "food_delivery"]),
            ("education", "education", vec!["coding", "games", "music", "shopping", "food_delivery"]),
            ("math", "math", vec!["games", "music"]),
            ("language_arts", "language arts", vec!["games", "music"]),
        ]
    );
    assert_eq!(POLICY_PACKS.len(), 17);
    for id in ["short_video", "shorts", "tiktok", "gaming", ""].iter() {
        assert!(policy_pack(id).is_none(), "{id} must not be a pack");
    }
    for pack in POLICY_PACKS.iter() {
        assert!(!pack.spoken.contains('_') && !pack.spoken.contains('\u{2014}') && !pack.spoken.contains('\u{2013}'));
        for exempt in pack.exempts {
            assert_eq!(policy_pack(exempt).map(|p| p.kind), Some(PackKind::Block), "{exempt} must be a block pack");
            assert!(!HARD_SAFETY.contains(exempt));
        }
    }
    assert!(pack_exempts("email", "social_media"));
    assert!(!pack_exempts("email", "games"));
    assert!(!pack_exempts("games", "music"), "a block pack exempts nothing");
    assert_eq!(policy_pack("nsfw").map(|p| p.kind), Some(PackKind::Block));
    assert_eq!(policy_pack("streaming").map(|p| p.kind), Some(PackKind::Block));
    assert!(!pack_exempts("work", "nsfw") && !pack_exempts("news", "streaming"));
    assert!(POLICY_PACKS.iter().filter(|p| p.id == "gambling").all(|p| p.kind == PackKind::Block));
    assert!(POLICY_PACKS.iter().all(|p| !p.exempts.contains(&"gambling")), "gambling has no exemptions");
}
