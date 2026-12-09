use sha2::{Digest, Sha256};
use leko_core::io::snapshot::{AddonSnapshot, SnapshotStore};
use leko_core::models::CustomVerifierSpec;
use leko_core::services::{
    pin_bundle, verify_pin, AddonRunner, BundleManifest, Challenge, NonceGuard, NonceIssuer,
    Verification, VerifierHook,
};
use std::fs;
use std::path::PathBuf;

struct Accept;
impl AddonRunner for Accept {
    fn run(&self, _snapshot: &AddonSnapshot, _config: &serde_json::Value, _challenge: &Challenge)
        -> Result<bool, String> {
        Ok(true)
    }
}

struct Crash;
impl AddonRunner for Crash {
    fn run(&self, _snapshot: &AddonSnapshot, _config: &serde_json::Value, _challenge: &Challenge)
        -> Result<bool, String> {
        Err("runner crashed".to_string())
    }
}

fn hash(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut text = String::with_capacity(64);
    for byte in digest {
        text.push_str(&format!("{:02x}", byte));
    }
    text
}

fn setup(label: &str) -> (PathBuf, CustomVerifierSpec, SnapshotStore) {
    let directory = std::env::temp_dir().join(format!("leko-verifier-{}-{}", std::process::id(), label));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).unwrap();
    fs::write(directory.join("checker.bin"), b"trusted code").unwrap();
    let spec = CustomVerifierSpec {
        addon_id: "checker".into(),
        sha256: hash(b"trusted code"),
        config: serde_json::json!({"mode": "strict"}),
    };
    let mut snapshots = SnapshotStore::new(&directory);
    snapshots.pin(&spec).unwrap();
    (directory, spec, snapshots)
}

#[test]
fn every_verifier_failure_returns_not_satisfied() {
    let (directory, spec, snapshots) = setup("failures");
    let mut guard = NonceGuard::default();
    let mut issuer = NonceIssuer::default();
    let mut hook = VerifierHook::new(&snapshots, &mut guard);

    assert_eq!(hook.evaluate(&spec, None, &issuer.issue()), Verification::NotSatisfied);
    assert_eq!(hook.evaluate(&spec, Some(&Crash), &issuer.issue()), Verification::NotSatisfied);

    let wrong_hash = CustomVerifierSpec { sha256: "00".repeat(32), ..spec.clone() };
    assert_eq!(hook.evaluate(&wrong_hash, Some(&Accept), &issuer.issue()), Verification::NotSatisfied);

    let missing = CustomVerifierSpec { addon_id: "absent".into(), ..spec.clone() };
    assert_eq!(hook.evaluate(&missing, Some(&Accept), &issuer.issue()), Verification::NotSatisfied);

    assert_eq!(hook.evaluate(&spec, Some(&Accept), &issuer.issue()), Verification::Satisfied);
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn a_replayed_nonce_or_a_changed_snapshot_is_refused() {
    let (directory, spec, snapshots) = setup("replay");
    let mut guard = NonceGuard::default();
    let mut issuer = NonceIssuer::default();
    let mut hook = VerifierHook::new(&snapshots, &mut guard);

    let nonce = issuer.issue();
    assert_eq!(hook.evaluate(&spec, Some(&Accept), &nonce), Verification::Satisfied);
    assert_eq!(hook.evaluate(&spec, Some(&Accept), &nonce), Verification::NotSatisfied);

    fs::write(directory.join("checker.bin"), b"tampered code").unwrap();
    assert_eq!(hook.evaluate(&spec, Some(&Accept), &issuer.issue()), Verification::NotSatisfied);
    fs::remove_dir_all(directory).unwrap();
}

fn clean(path: &std::path::Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(entries) = fs::read_dir(path) {
            for entry in entries.flatten() {
                let child = entry.path();
                if child.is_dir() {
                    let _ = fs::set_permissions(&child, fs::Permissions::from_mode(0o755));
                    clean(&child);
                } else {
                    let _ = fs::set_permissions(&child, fs::Permissions::from_mode(0o644));
                }
            }
        }
    }
    let _ = fs::remove_dir_all(path);
}

fn bundle(label: &str) -> (PathBuf, PathBuf, CustomVerifierSpec) {
    let base = std::env::temp_dir().join(format!("leko-pin-{}-{}", std::process::id(), label));
    clean(&base);
    let source = base.join("source");
    let quarantine = base.join("quarantine");
    fs::create_dir_all(&source).unwrap();
    fs::create_dir_all(&quarantine).unwrap();

    let payload = b"payload";
    let config = serde_json::json!({"mode": "strict"});
    let manifest = serde_json::json!({
        "version": 1,
        "addon_id": "checker",
        "config_sha256": hash(&serde_json::to_vec(&config).unwrap()),
        "files": [{"name": "addon.sh", "sha256": hash(payload)}],
    });
    let parsed: BundleManifest = serde_json::from_value(manifest.clone()).unwrap();
    let digest = leko_core::services::manifest_digest(&parsed);
    let spec = CustomVerifierSpec {
        addon_id: "checker".into(),
        sha256: digest,
        config,
    };
    fs::write(source.join("addon.sh"), payload).unwrap();
    fs::write(source.join("manifest.json"), serde_json::to_vec(&manifest).unwrap()).unwrap();
    pin_bundle(&source, &quarantine, &spec).unwrap();
    (source, quarantine, spec)
}

#[test]
fn pin_copies_a_hashed_bundle_into_the_snapshot_root() {
    let (source, quarantine, spec) = bundle("copy");
    assert!(source.join("addon.sh").exists());
    let pinned = fs::read_dir(&quarantine).unwrap().count();
    assert_eq!(pinned, 1);
    assert!(verify_pin(&quarantine, &spec));
    clean(source.parent().unwrap());
}

#[test]
fn source_edits_cannot_change_a_pinned_snapshot() {
    let (source, quarantine, spec) = bundle("immutable");
    fs::write(source.join("addon.sh"), b"tampered").unwrap();
    let manifest = serde_json::json!({
        "version": 1,
        "addon_id": "checker",
        "config_sha256": hash(&serde_json::to_vec(&spec.config).unwrap()),
        "files": [{"name": "addon.sh", "sha256": hash(b"tampered")}],
    });
    fs::write(source.join("manifest.json"), serde_json::to_vec(&manifest).unwrap()).unwrap();
    assert!(verify_pin(&quarantine, &spec));
    clean(source.parent().unwrap());
}

#[test]
fn a_partial_pin_write_keeps_the_previous_snapshot() {
    let (source, quarantine, spec) = bundle("partial");
    let changed = CustomVerifierSpec {
        config: serde_json::json!({"mode": "other"}),
        ..spec.clone()
    };
    let manifest = serde_json::json!({
        "version": 1,
        "addon_id": "checker",
        "config_sha256": hash(&serde_json::to_vec(&changed.config).unwrap()),
        "files": [{"name": "addon.sh", "sha256": hash(b"payload")}],
    });
    fs::write(source.join("manifest.json"), serde_json::to_vec(&manifest).unwrap()).unwrap();
    let parsed: BundleManifest = serde_json::from_value(manifest).unwrap();
    let changed = CustomVerifierSpec { sha256: leko_core::services::manifest_digest(&parsed), ..changed };

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&quarantine, fs::Permissions::from_mode(0o555)).unwrap();
    }
    assert!(pin_bundle(&source, &quarantine, &changed).is_err());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&quarantine, fs::Permissions::from_mode(0o755)).unwrap();
    }
    assert!(verify_pin(&quarantine, &spec));
    clean(source.parent().unwrap());
}

#[test]
fn a_broken_manifest_is_reported_without_overwriting() {
    let (source, quarantine, spec) = bundle("broken");
    let path = source.join("manifest.json");
    fs::write(&path, b"{not json").unwrap();
    let before = fs::read(&path).unwrap();
    assert!(pin_bundle(&source, &quarantine, &spec).is_err());
    assert_eq!(fs::read(&path).unwrap(), before);
    assert!(verify_pin(&quarantine, &spec));
    clean(source.parent().unwrap());
}

#[test]
fn an_unknown_snapshot_version_is_refused() {
    let (source, quarantine, spec) = bundle("version");
    let manifest = serde_json::json!({
        "version": 99,
        "addon_id": "checker",
        "config_sha256": hash(&serde_json::to_vec(&spec.config).unwrap()),
        "files": [{"name": "addon.sh", "sha256": hash(b"payload")}],
    });
    fs::write(source.join("manifest.json"), serde_json::to_vec(&manifest).unwrap()).unwrap();
    assert!(pin_bundle(&source, &quarantine, &spec).is_err());
    assert!(verify_pin(&quarantine, &spec));
    clean(source.parent().unwrap());
}

fn script_addon(directory: &std::path::Path, name: &str, body: &str) -> CustomVerifierSpec {
    use std::os::unix::fs::PermissionsExt;
    let text = format!("#!/bin/sh\n{}\n", body);
    let path = directory.join(format!("{}.bin", name));
    fs::write(&path, &text).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    CustomVerifierSpec { addon_id: name.into(), sha256: hash(text.as_bytes()), config: serde_json::json!({}) }
}

const ECHO_NONCE: &str = r#"read line
id=$(printf '%s' "$line" | sed 's/.*"challenge_id":"\([^"]*\)".*/\1/')
nonce=$(printf '%s' "$line" | sed 's/.*"nonce":"\([^"]*\)".*/\1/')"#;

#[test]
fn the_rules_own_verifier_spec_runs_and_only_a_real_satisfied_exit_unlocks() {
    use leko_core::domain::{allow_edit, ChangeDirection, EditDecision, ProposedEdit, SealProof};
    use leko_core::models::Seal;
    use leko_core::services::verify_rule_spec;
    let directory = std::env::temp_dir().join(format!("leko-rule-spec-{}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).unwrap();
    let reply = |status: &str, nonce: &str| format!("{ECHO_NONCE}\nprintf '{{\"challenge_id\":\"%s\",\"nonce\":\"%s\",\"status\":\"{status}\"}}' \"$id\" \"{nonce}\"");

    let good = script_addon(&directory, "good", &reply("satisfied", "$nonce"));
    assert_eq!(verify_rule_spec(&good, &directory, None), Verification::Satisfied, "the pinned add-on itself runs");
    let pointed = CustomVerifierSpec { config: serde_json::json!({"executable": "/usr/bin/true"}), ..good.clone() };
    assert_eq!(verify_rule_spec(&pointed, &directory, None), Verification::Satisfied, "a config path never replaces the pinned file");

    let refused = script_addon(&directory, "refused", &reply("refused", "$nonce"));
    assert_eq!(verify_rule_spec(&refused, &directory, None), Verification::NotSatisfied);
    let stale = script_addon(&directory, "stale", &reply("satisfied", "0000"));
    assert_eq!(verify_rule_spec(&stale, &directory, None), Verification::NotSatisfied, "a wrong nonce is refused");
    let failing = script_addon(&directory, "failing", &format!("{}\nexit 1", reply("satisfied", "$nonce")));
    assert_eq!(verify_rule_spec(&failing, &directory, None), Verification::NotSatisfied, "a non-zero exit is refused");

    let changed = CustomVerifierSpec { sha256: "00".repeat(32), ..good.clone() };
    assert_eq!(verify_rule_spec(&changed, &directory, None), Verification::NotSatisfied, "a changed sha stays locked");
    let missing = CustomVerifierSpec { addon_id: "absent".into(), ..good.clone() };
    assert_eq!(verify_rule_spec(&missing, &directory, None), Verification::NotSatisfied, "no add-on means locked");
    let prompt = CustomVerifierSpec { config: serde_json::json!({"recipe": {"kind": "prompt", "text": "say yes"}}), ..good.clone() };
    assert_eq!(verify_rule_spec(&prompt, &directory, None), Verification::NotSatisfied, "a prompt recipe never answers itself");

    let moment = leko_core::Moment::parse("2026-01-01T00:00:00Z", chrono_tz::UTC).unwrap();
    let mut rule = leko_core::models::TechnologyManagementRule {
        id: "rule-1".into(), name: "Study".into(), enabled: true,
        target: leko_core::models::Target::SpecificApps { apps: vec!["a".into()] },
        schedule: Default::default(), penalty: Some(leko_core::models::Penalty::ForceClosePenalty),
        pass: Default::default(), seal: Seal::NoSeal,
        created_at: "2026-01-01T00:00:00Z".into(), updated_at: "2026-01-01T00:00:00Z".into(),
    };
    let weaken = ProposedEdit { field: "penalty".into(), direction: ChangeDirection::Weaken };
    rule.seal = Seal::CustomVerifier { spec: changed.clone(), fallback_seal: None };
    assert_eq!(allow_edit(&rule, &weaken, &moment, &SealProof::default()), EditDecision::Blocked);
    let proven = SealProof { verifier_satisfied: true, ..SealProof::default() };
    assert_eq!(allow_edit(&rule, &weaken, &moment, &proven), EditDecision::Allowed);
    rule.seal = Seal::CustomVerifier { spec: changed, fallback_seal: Some(Box::new(Seal::TypingSeal { mode: leko_core::models::TypingMode::RandomText, length: 20 })) };
    assert_eq!(allow_edit(&rule, &weaken, &moment, &SealProof::default()), EditDecision::Blocked, "the fallback seal still applies");
    let typed = SealProof { typing_ok: true, ..SealProof::default() };
    assert_eq!(allow_edit(&rule, &weaken, &moment, &typed), EditDecision::Allowed, "the fallback opens only with its own proof");
    fs::remove_dir_all(directory).unwrap();
}
