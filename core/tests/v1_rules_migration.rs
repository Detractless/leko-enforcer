use std::fs;
use std::path::PathBuf;

use leko_core::models::{Penalty, Schedule, Seal, Target, TechnologyManagementRule};
use leko_core::store::rules_migration::{allocate_rule_id, migrate_rules_file, read_next_rule_number, MigrationOutcome, BACKUP_NAME};
use leko_core::store::{load, save, NativeStore};

fn rule(id: &str, name: &str) -> TechnologyManagementRule {
    TechnologyManagementRule {
        id: id.into(),
        name: name.into(),
        enabled: true,
        target: Target::SpecificApps { apps: vec!["com.example.App".into()] },
        schedule: Schedule::default(),
        penalty: Some(Penalty::ForceClosePenalty),
        pass: Default::default(),
        seal: Seal::NoSeal,
        created_at: "2026-01-01T00:00:00Z".into(),
        updated_at: "2026-01-01T00:00:00Z".into(),
    }
}

fn scratch(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("leko-v1-migration-{label}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_legacy(path: &PathBuf, rules: Vec<TechnologyManagementRule>) -> Vec<u8> {
    save(path, &NativeStore { version: 1, rules }).unwrap();
    fs::read(path).unwrap()
}

/// AC-004: "first startup backs the file up once, then padded ids with a monotonic counter"
#[test]
fn migration_backs_up_once_and_uses_monotonic_padded_ids() {
    let dir = scratch("ids");
    let path = dir.join("rules.json");
    let original = write_legacy(&path, vec![rule("rule-1", "A"), rule("rule-7", "B"), rule("custom-x", "C")]);

    let outcome = migrate_rules_file(&path).unwrap();
    assert!(matches!(outcome, MigrationOutcome::Migrated { rules: 3, .. }), "{outcome:?}");
    let backup = dir.join(BACKUP_NAME);
    assert_eq!(fs::read(&backup).unwrap(), original, "the backup is the file as it was");
    let ids: Vec<String> = load(&path).unwrap().rules.into_iter().map(|rule| rule.id).collect();
    assert_eq!(ids, ["rule-001", "rule-002", "rule-003"]);
    assert_eq!(read_next_rule_number(&path), Some(4));

    // A second start changes nothing and writes no new backup.
    let migrated = fs::read(&path).unwrap();
    assert_eq!(migrate_rules_file(&path).unwrap(), MigrationOutcome::AlreadyMigrated);
    assert_eq!(fs::read(&path).unwrap(), migrated);
    assert_eq!(fs::read(&backup).unwrap(), original, "the backup is never rewritten");

    // A deleted number is never reused.
    let existing: Vec<String> = ids.clone();
    assert_eq!(allocate_rule_id(&path, &existing).unwrap(), "rule-004");
    let mut store = load(&path).unwrap();
    store.rules.retain(|rule| rule.id != "rule-003");
    save(&path, &store).unwrap();
    let after_delete: Vec<String> = store.rules.iter().map(|rule| rule.id.clone()).collect();
    assert_eq!(allocate_rule_id(&path, &after_delete).unwrap(), "rule-005");
    assert_eq!(read_next_rule_number(&path), Some(6));
    let _ = fs::remove_dir_all(&dir);
}

/// AC-005: "Block and the-app wrappers are stripped from names and duplicates are numbered"
#[test]
fn legacy_block_and_the_app_wrappers_are_stripped_and_duplicates_numbered() {
    let dir = scratch("names");
    let path = dir.join("rules.json");
    write_legacy(
        &path,
        vec![
            rule("rule-1", "Block YouTube"),
            rule("rule-2", "Block the Vivaldi app"),
            rule("rule-3", "Anki"),
            rule("rule-4", "Block the Anki app"),
            rule("rule-5", "Study time"),
        ],
    );
    migrate_rules_file(&path).unwrap();
    let names: Vec<String> = load(&path).unwrap().rules.into_iter().map(|rule| rule.name).collect();
    assert_eq!(names, ["YouTube", "Vivaldi", "Anki", "Anki 2", "Study time"]);
    let mut lowered: Vec<String> = names.iter().map(|name| name.to_lowercase()).collect();
    lowered.sort();
    lowered.dedup();
    assert_eq!(lowered.len(), names.len(), "two rules share a display name");
    let _ = fs::remove_dir_all(&dir);
}

/// AC-007: "a missing, empty or corrupt rules.json is reported and left untouched"
#[test]
fn corrupt_or_missing_rules_json_is_reported_and_left_untouched() {
    let dir = scratch("corrupt");
    let path = dir.join("rules.json");

    assert_eq!(migrate_rules_file(&path).unwrap(), MigrationOutcome::Missing);
    assert!(!path.exists() && !dir.join(BACKUP_NAME).exists(), "a missing file must stay missing");

    fs::write(&path, b"").unwrap();
    let empty = migrate_rules_file(&path).unwrap();
    assert_eq!(empty, MigrationOutcome::Empty);
    assert!(empty.report().is_some(), "an empty file is reported");
    assert_eq!(fs::read(&path).unwrap(), b"");

    for bad in [&b"{ this is not json"[..], &b"{\"version\":1,\"rules\":[{\"id\":5}]}"[..], &b"{\"version\":99,\"rules\":[]}"[..]] {
        fs::write(&path, bad).unwrap();
        let outcome = migrate_rules_file(&path).unwrap();
        assert!(matches!(outcome, MigrationOutcome::Corrupt(_)), "{outcome:?}");
        assert!(outcome.report().unwrap().contains("untouched"));
        assert_eq!(fs::read(&path).unwrap(), bad, "the unreadable file was changed");
    }
    assert!(!dir.join(BACKUP_NAME).exists(), "no backup is made for data that could not be parsed");
    assert_eq!(read_next_rule_number(&path), None);
    let _ = fs::remove_dir_all(&dir);
}

fn state_json(dir: &PathBuf, name: &str, text: &str) {
    fs::write(dir.join(name), text).unwrap();
}

fn read_json(dir: &PathBuf, name: &str) -> serde_json::Value {
    serde_json::from_slice(&fs::read(dir.join(name)).unwrap()).unwrap()
}

fn keys(value: &serde_json::Value) -> Vec<String> {
    let mut keys: Vec<String> = value.as_object().unwrap().keys().cloned().collect();
    keys.sort();
    keys
}

/// AC-004: renumbered rules keep their pass, usage and proof state, backed up once, never remapped twice
#[test]
fn migration_moves_per_rule_state_to_the_new_ids_once() {
    let dir = scratch("state");
    let path = dir.join("rules.json");
    write_legacy(&path, vec![rule("yt", "A"), rule("rd", "B")]);
    let pass = r#"{"version":1,"passes":{"rd":{"rule_id":"rd","requirement":"x","earned_at":"t","window_key":"w","used_in_window":1}}}"#;
    let usage = r#"{"version":1,"rules":{"yt":{"rule_id":"yt","period_key":"p","active_seconds":9,"sessions":2}}}"#;
    let proof = r#"{"version":1,"unseal_requests":{"yt":{"wall_utc":"t","uptime_ms":1,"boot":"b"}},"used_challenges":{"nonce-1":"yt"},"password_tries":{"rd":{"failures":2,"locked_until":null}}}"#;
    state_json(&dir, "rules.pass-state.json", pass);
    state_json(&dir, "rules.usage-state.json", usage);
    state_json(&dir, "rules.proof-state.json", proof);

    migrate_rules_file(&path).unwrap();
    for (name, original) in [("pass", pass), ("usage", usage), ("proof", proof)] {
        let backup = fs::read_to_string(dir.join(format!("rules.{name}-state.pre-v1-migration.json"))).unwrap();
        assert_eq!(backup, original, "{name} backup is the file as it was");
    }
    let passes = read_json(&dir, "rules.pass-state.json");
    assert_eq!(keys(&passes["passes"]), ["rule-002"]);
    assert_eq!(passes["passes"]["rule-002"]["rule_id"], "rule-002");
    let usage_now = read_json(&dir, "rules.usage-state.json");
    assert_eq!(keys(&usage_now["rules"]), ["rule-001"]);
    assert_eq!(usage_now["rules"]["rule-001"]["rule_id"], "rule-001");
    assert_eq!(usage_now["rules"]["rule-001"]["active_seconds"], 9);
    let proof_now = read_json(&dir, "rules.proof-state.json");
    assert_eq!(keys(&proof_now["unseal_requests"]), ["rule-001"]);
    assert_eq!(keys(&proof_now["password_tries"]), ["rule-002"]);
    assert_eq!(proof_now["used_challenges"]["nonce-1"], "yt", "challenge nonces are not rule ids");

    // A second start, and a crash that left the counter unsaved, both give the same files.
    let settled = [fs::read(dir.join("rules.pass-state.json")).unwrap(), fs::read(dir.join("rules.usage-state.json")).unwrap()];
    assert_eq!(migrate_rules_file(&path).unwrap(), MigrationOutcome::AlreadyMigrated);
    fs::remove_file(dir.join("rules.next-rule-number.json")).unwrap();
    migrate_rules_file(&path).unwrap();
    assert_eq!(fs::read(dir.join("rules.pass-state.json")).unwrap(), settled[0]);
    assert_eq!(fs::read(dir.join("rules.usage-state.json")).unwrap(), settled[1]);
    assert_eq!(read_json(&dir, "rules.proof-state.json"), proof_now);
    assert_eq!(fs::read_to_string(dir.join("rules.usage-state.pre-v1-migration.json")).unwrap(), usage, "backups are never rewritten");
    let _ = fs::remove_dir_all(&dir);
}

/// AC-004: create, delete, create hands out a fresh number, even before the first migration
#[test]
fn create_delete_create_never_reuses_a_number_and_survives_migration() {
    let dir = scratch("reuse");
    let path = dir.join("rules.json");
    write_legacy(&path, vec![rule("old-a", "A")]);
    let first = allocate_rule_id(&path, &["old-a".to_string()]).unwrap();
    assert_eq!(first, "rule-001");
    // Allocating before the migration must not stop the migration from running.
    assert!(matches!(migrate_rules_file(&path).unwrap(), MigrationOutcome::Migrated { rules: 1, .. }));
    assert_eq!(load(&path).unwrap().rules[0].id, "rule-001");
    // The renumbered rule took rule-001, so the next number must still move forward.
    let second = allocate_rule_id(&path, &["rule-001".to_string()]).unwrap();
    assert_eq!(second, "rule-002");
    // Delete the newest and create again: the number is not handed out twice.
    let third = allocate_rule_id(&path, &["rule-001".to_string()]).unwrap();
    assert_eq!(third, "rule-003");
    assert_eq!(migrate_rules_file(&path).unwrap(), MigrationOutcome::AlreadyMigrated);
    let _ = fs::remove_dir_all(&dir);
}
