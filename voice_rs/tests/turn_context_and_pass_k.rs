use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::time::{Duration, Instant};

use leko_core::io::SystemClock;
use leko_core::models::{Pass, PassCap, PassLength, PassRequirement, Penalty, Schedule, Seal, Target, TypingMode};
use leko_core::store::proof_state::{load_proof_state, proof_state_path, update_proof_state};
use leko_core::services::{
    load_pass_state, load_usage_state, pass_state_path, save_usage_state, usage_state_path,
    RuleUsage, UsageStateFile, USAGE_STATE_VERSION,
};
use leko_core::store::native_json::NativeStore;
use leko_core::{Clock, Moment, TechnologyManagementRule};
use leko_voice::seal_gate::UNREADABLE;
use leko_voice::spoken_to_written::normalize_written_text;
use leko_voice::turn_context::{
    append_decision_log, build_draft, next_verification_style, should_verify, TurnContext,
};

#[test]
fn pass_k_turn_context_draft_and_verification_hold() {
    assert_eq!(normalize_written_text("block for twenty five minutes"), "block for 25 minutes");

    let now = Instant::now();
    let mut ctx = TurnContext::new(Duration::from_secs(50));
    ctx.note_reply("Okay, what site?", now);
    assert!(!ctx.is_expired(now + Duration::from_secs(45)));
    assert!(ctx.expire_if_needed(now + Duration::from_secs(51)));
    assert!(ctx.last_assistant_reply.is_empty());

    let mut extracted = BTreeMap::new();
    extracted.insert("target".to_string(), "youtube.com".to_string());
    let step = build_draft("block youtube for twenty five minutes", &extracted, true);
    assert_eq!(step.missing, vec!["duration"]);
    assert!(step.ask_seal);

    assert!(!should_verify(true, false, true, true, true, 0.05));
    assert!(!should_verify(false, true, false, false, false, 0.90));
    assert!(should_verify(false, false, true, false, false, 0.90));

    let (s1, _) = next_verification_style(&mut ctx);
    let (s2, _) = next_verification_style(&mut ctx);
    let (s3, _) = next_verification_style(&mut ctx);
    assert_eq!((s1, s2, s3), ("A", "B", "C"));

    let tmp = tempfile::tempdir().unwrap();
    let log_path = tmp.path().join("decision_log.jsonl");
    append_decision_log(&log_path, &serde_json::json!({"utterance":"hi","outcome":"greeting"})).unwrap();
    append_decision_log(&log_path, &serde_json::json!({"utterance":"bye","outcome":"ack"})).unwrap();
    let lines = std::fs::read_to_string(&log_path).unwrap();
    assert_eq!(lines.lines().count(), 2);
}

#[test]
fn live_core_command_execution_pill_config_and_normalization_hold_headless() {
    let dir = tempfile::tempdir().expect("tempdir");
    let rules_path = dir.path().join("rules.json");
    let pill_cfg_path = dir.path().join("pill-config.json");
    let log_path = dir.path().join("decision_log.jsonl");

    // 1. Create, inspect, seal, and delete rules via execute_core_command
    let create_msg = leko_voice::turn_context::execute_core_command(
        "change_state",
        "block reddit.com",
        &rules_path,
        &pill_cfg_path,
    )
    .expect("create rule");
    assert!(create_msg.contains("reddit.com"));
    assert!(rules_path.is_file());

    let inspect_msg = leko_voice::turn_context::execute_core_command(
        "inspect_state",
        "what rules are active",
        &rules_path,
        &pill_cfg_path,
    )
    .expect("inspect rules");
    assert!(inspect_msg.contains("1 active rules"));

    let seal_msg = leko_voice::turn_context::execute_core_command(
        "change_state",
        "seal reddit.com",
        &rules_path,
        &pill_cfg_path,
    )
    .expect("seal rule");
    assert!(seal_msg.contains("Sealed"));

    // Sealed rule cannot be deleted
    let del_sealed = leko_voice::turn_context::execute_core_command(
        "change_state",
        "delete reddit.com",
        &rules_path,
        &pill_cfg_path,
    )
    .expect("delete sealed");
    assert!(del_sealed.contains("No matching unsealed"));

    // 2. Update pill-config.json
    let theme_msg = leko_voice::turn_context::execute_core_command(
        "change_state",
        "switch to light mode",
        &rules_path,
        &pill_cfg_path,
    )
    .expect("theme update");
    assert!(theme_msg.contains("light"));
    let cfg_txt = std::fs::read_to_string(&pill_cfg_path).unwrap();
    assert!(cfg_txt.contains("\"light\""));

    // 3. RMS normalization & fail-open voiceprint when voiceprint.json is absent
    let mut quiet = vec![0.01_f32; 3200];
    leko_voice::audio::normalize_quiet_speech(&mut quiet);
    assert!(quiet[0] > 0.05);
    assert!(leko_voice::ui_bridge::verify_speaker_voiceprint(&quiet, dir.path()));

    // 4. Decision log append
    leko_voice::turn_context::append_decision_log(
        &log_path,
        &serde_json::json!({"outcome":"change_state"}),
    )
    .unwrap();
    assert!(std::fs::read_to_string(&log_path).unwrap().contains("change_state"));
}

const LONG_SEAL: Seal = Seal::CountdownSeal { wait_seconds: 3600, unseal_requested_at: None };

fn site_rule(id: &str, site: &str, seal: Seal, pass: Pass) -> TechnologyManagementRule {
    TechnologyManagementRule {
        id: id.into(),
        name: format!("Block {site}"),
        enabled: true,
        target: Target::SpecificWebsites { sites: vec![site.into()] },
        schedule: Schedule::default(),
        penalty: Some(Penalty::ForceClosePenalty),
        pass,
        seal,
        created_at: "2026-01-01T00:00:00Z".into(),
        updated_at: "2026-01-01T00:00:00Z".into(),
    }
}

fn rules_file(rules: Vec<TechnologyManagementRule>) -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("rules.json");
    leko_core::store::atomic::save(&path, &NativeStore { version: 1, rules }).unwrap();
    (dir, path)
}

fn say(text: &str, rules_path: &Path) -> String {
    leko_voice::turn_context::execute_core_command("change_state", text, rules_path, Path::new(""))
        .unwrap_or_else(|| panic!("no reply to {text:?}"))
}

fn saved(rules_path: &Path) -> Vec<TechnologyManagementRule> {
    leko_core::store::atomic::load(rules_path).unwrap().rules
}

fn utc_now() -> Moment {
    SystemClock::new("UTC".parse().unwrap()).moment()
}

#[test]
fn voice_turning_a_rule_off_obeys_its_seal() {
    let queued = Seal::QueuedDelaySeal { delay_seconds: 60, pending_edits: vec![] };
    let (_dir, path) = rules_file(vec![
        site_rule("rule-1", "reddit.com", LONG_SEAL, Pass::NoPass),
        site_rule("rule-2", "youtube.com", queued, Pass::NoPass),
        site_rule("rule-3", "x.com", Seal::NoSeal, Pass::NoPass),
    ]);
    let before = std::fs::read(&path).unwrap();
    for text in ["turn off reddit.com", "disable reddit.com", "pause reddit.com"] {
        let reply = say(text, &path);
        assert!(reply.contains("seal blocks"), "{text}: {reply}");
        assert_eq!(std::fs::read(&path).unwrap(), before, "{text} changed the file");
    }

    let reply = say("disable youtube.com", &path);
    assert!(reply.contains("Queued"), "{reply}");
    let rules = saved(&path);
    assert!(rules[1].enabled, "a queued turn-off must not land yet");
    let Seal::QueuedDelaySeal { pending_edits, .. } = &rules[1].seal else { panic!("seal changed") };
    assert_eq!(pending_edits.len(), 1);
    assert_eq!((pending_edits[0].key.as_str(), pending_edits[0].value.as_str()), ("enabled", "false"));

    assert!(say("turn off x.com", &path).contains("is now off"));
    assert!(!saved(&path)[2].enabled);
    assert!(say("turn on x.com", &path).contains("is now on"));
    assert!(saved(&path)[2].enabled);

    let settled = std::fs::read(&path).unwrap();
    assert!(say("turn off", &path).contains("Which rule"));
    assert!(say("turn off example.org", &path).contains("No rule matches example.org"));
    assert_eq!(std::fs::read(&path).unwrap(), settled, "a command naming no rule changed the file");
    assert!(saved(&path)[0].enabled && saved(&path)[0].seal == LONG_SEAL);
}

#[test]
fn voice_seal_delete_and_pass_never_get_around_a_seal() {
    let earn = |requirement| Pass::EarnPass {
        requirement,
        length: PassLength::TimedPass { minutes: 5 },
        cap: PassCap::LimitedPasses { max_per_window: 2 },
    };
    let engagement = PassRequirement::EngagementPass { targets: vec!["notes".into()], required_seconds: 30 };
    let (_dir, path) = rules_file(vec![
        site_rule("rule-1", "reddit.com", LONG_SEAL, Pass::NoPass),
        site_rule("rule-2", "x.com", Seal::NoSeal, Pass::NoPass),
        site_rule("rule-3", "youtube.com", Seal::NoSeal, earn(PassRequirement::CountdownPass { wait_seconds: 60 })),
        site_rule("rule-5", "tiktok.com", Seal::NoSeal, earn(engagement)),
    ]);
    let before = std::fs::read(&path).unwrap();
    assert!(say("seal reddit.com", &path).contains("already sealed"));
    assert!(say("delete", &path).contains("Which rule"));
    assert!(say("remove that rule", &path).contains("Which rule"));
    assert!(say("delete reddit.com", &path).contains("No matching unsealed"));
    assert!(say("edit reddit.com", &path).contains("leko app"));
    assert_eq!(std::fs::read(&path).unwrap(), before, "seal, delete or edit got around the seal");
    assert_eq!(saved(&path)[0].seal, LONG_SEAL);

    let pass_path = pass_state_path(&path);
    assert!(say("pass for x.com", &path).contains("has no pass"));
    assert!(say("give me a pass for youtube.com", &path).contains("countdown"));
    assert!(say("pass for tiktok.com", &path).contains("30 focus seconds and 0"));
    assert!(!pass_path.exists(), "a pass was recorded without its requirement");

    let usage_path = usage_state_path(&path);
    let usage = RuleUsage { rule_id: "rule-5".into(), engagement_seconds: 40, ..RuleUsage::default() };
    let usage_file = UsageStateFile { version: USAGE_STATE_VERSION, rules: HashMap::from([("rule-5".to_string(), usage)]) };
    save_usage_state(&usage_path, &usage_file).unwrap();
    let start = utc_now();
    assert!(say("unblock tiktok.com", &path).contains("Recorded a pass for Block tiktok.com"));
    let passes = load_pass_state(&pass_path).unwrap().passes;
    assert_eq!(passes.keys().collect::<Vec<_>>(), vec!["rule-5"], "only the named rule gets the pass");
    let earned = Moment::parse(&passes["rule-5"].earned_at, start.zone).unwrap();
    assert!((earned.utc - start.utc).num_seconds().abs() < 120, "earned_at is not the real time");
    assert_eq!(load_usage_state(&usage_path).unwrap().rules["rule-5"].engagement_seconds, 0);
    assert_eq!(std::fs::read(&path).unwrap(), before, "a pass must not change the rules file");

    assert!(say("credit x.com", &path).contains("Created a rule blocking x.com"));
    let rules = saved(&path);
    assert!(rules.iter().take(4).all(|rule| rule.enabled), "\"credit\" turned a rule off");
    assert_eq!(rules[4].id, "rule-6", "a new rule must not reuse a taken id");
    let created = Moment::parse(&rules[4].created_at, start.zone).unwrap();
    assert!((created.utc - start.utc).num_seconds().abs() < 120, "created_at is not the real time");

    std::fs::write(&path, "{not json").unwrap();
    for text in ["turn off reddit.com", "block reddit.com", "pass for tiktok.com"] {
        assert_eq!(say(text, &path), UNREADABLE, "{text}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{not json", "{text} overwrote a corrupt file");
    }
    let inspect = leko_voice::turn_context::execute_core_command("inspect_state", "what rules", &path, Path::new(""));
    assert_eq!(inspect.as_deref(), Some(UNREADABLE));
}

#[test]
fn maeve_starts_a_countdown_unlock_and_refuses_challenge_seals() {
    let typing = Seal::TypingSeal { mode: TypingMode::ExactText, length: 20 };
    let password = Seal::PartnerPasswordSeal { password_hash: "pbkdf2$1$c2FsdA$aGFzaA".into() };
    let typing_pass = Pass::EarnPass {
        requirement: PassRequirement::TypingPass,
        length: PassLength::TimedPass { minutes: 5 },
        cap: PassCap::LimitedPasses { max_per_window: 2 },
    };
    let (_dir, path) = rules_file(vec![
        site_rule("rule-1", "x.com", Seal::NoSeal, Pass::NoPass),
        site_rule("rule-2", "reddit.com", typing, typing_pass),
        site_rule("rule-3", "news.com", password, Pass::NoPass),
    ]);
    let proofs = proof_state_path(&path);

    // A voice-made seal is a countdown that voice can start, not a permanent lock.
    assert!(say("seal x.com", &path).contains("5-minute countdown"));
    assert_eq!(say("start unlock for x.com", &path), "Unlock started for Block x.com. It opens in 5 minutes.");
    let first = load_proof_state(&proofs).unwrap().unseal_requests["rule-1"].clone();
    assert!(say("start unlock for x.com", &path).contains("Unlock already started for Block x.com"));
    assert_eq!(load_proof_state(&proofs).unwrap().unseal_requests["rule-1"], first, "asking again keeps the first start");
    assert!(say("turn off x.com", &path).contains("seal blocks"), "the wait has not run yet");
    assert!(saved(&path)[0].enabled);
    update_proof_state(&proofs, |state| {
        let request = state.unseal_requests.get_mut("rule-1").unwrap();
        request.uptime_ms = request.uptime_ms.saturating_sub(10 * 60 * 1000);
        Ok(())
    })
    .unwrap();
    assert!(say("turn off x.com", &path).contains("is now off"), "a finished countdown opens the rule");
    assert!(!saved(&path)[0].enabled);

    let before = std::fs::read(&path).unwrap();
    for (site, id) in [("reddit.com", "rule-2"), ("news.com", "rule-3")] {
        let reply = say(&format!("start unlock for {site}"), &path);
        assert!(reply.contains("unlock it in the leko app") && reply.contains("Nothing changed"), "{site}: {reply}");
        assert!(say(&format!("turn off {site}"), &path).contains("seal blocks"), "{site}");
        assert!(say(&format!("delete {site}"), &path).contains("No matching unsealed"), "{site}");
        assert!(!load_proof_state(&proofs).unwrap().unseal_requests.contains_key(id), "{site} got a start");
    }
    assert!(say("pass for reddit.com", &path).contains("leko app"), "a typing pass needs the app");
    assert!(say("unlock reddit.com", &path).contains("leko app"));
    assert!(say("start unlock", &path).contains("Which rule"));
    assert_eq!(std::fs::read(&path).unwrap(), before, "a challenge seal changed by voice");
    assert!(load_proof_state(&proofs).unwrap().unseal_requests.len() == 1);
}
