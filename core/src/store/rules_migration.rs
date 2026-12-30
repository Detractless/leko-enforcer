//! One-time v1.0 migration of `rules.json`: back the file up, give rules zero-padded ids
//! (`rule-001`), clean legacy names, and persist a monotonic `next_rule_number` so a deleted
//! number is never handed out again. A missing, empty or corrupt file is reported and left alone.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{CoreError, CoreResult};
use crate::store::atomic::{lock, save};
use crate::services::{pass_state, usage_state};
use crate::store::native_json::NativeStore;
use crate::store::proof_state::{load_proof_state, proof_state_path, save_proof_state};
use crate::store::rule_name_cleanup::clean_names;

/// The one-time copy of the file as the earlier version left it.
pub const BACKUP_NAME: &str = "rules.pre-v1-migration.json";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MigrationOutcome {
    Missing,
    Empty,
    Corrupt(String),
    AlreadyMigrated,
    Migrated { rules: usize, backup: PathBuf },
}

impl MigrationOutcome {
    /// A plain sentence for the log, or None when there is nothing to tell.
    pub fn report(&self) -> Option<String> {
        match self {
            MigrationOutcome::Missing | MigrationOutcome::AlreadyMigrated => None,
            MigrationOutcome::Empty => Some("The rules file is empty, so it was left as it is.".to_string()),
            MigrationOutcome::Corrupt(why) => Some(format!("The rules file could not be read, so it was left untouched: {why}")),
            MigrationOutcome::Migrated { rules, backup } => {
                Some(format!("Updated {rules} rules to the v1.0 format. The old file is saved as {}.", backup.display()))
            }
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Counter {
    next_rule_number: u32,
    /// True once the one-time renumbering has run. Allocating before it never sets this.
    #[serde(default)]
    migrated: bool,
}

fn read_counter(rules_path: &Path) -> Option<Counter> {
    let bytes = fs::read(counter_path(rules_path)).ok()?;
    serde_json::from_slice::<Counter>(&bytes).ok()
}

/// Where the persisted counter lives, next to the rules file: `rules.next-rule-number.json`.
pub fn counter_path(rules_path: &Path) -> PathBuf {
    let stem = rules_path.file_stem().and_then(|value| value.to_str()).unwrap_or("rules");
    rules_path.with_file_name(format!("{stem}.next-rule-number.json"))
}

/// The persisted next number, or None before the migration has run.
pub fn read_next_rule_number(rules_path: &Path) -> Option<u32> {
    read_counter(rules_path).map(|counter| counter.next_rule_number)
}

fn write_counter(rules_path: &Path, next: u32, migrated: bool) -> CoreResult<()> {
    let path = counter_path(rules_path);
    let temp = path.with_extension("json.tmp");
    let bytes = serde_json::to_vec_pretty(&Counter { next_rule_number: next, migrated }).map_err(|error| CoreError::Parse(error.to_string()))?;
    fs::write(&temp, bytes).map_err(|error| CoreError::Io(error.to_string()))?;
    fs::rename(&temp, &path).map_err(|error| CoreError::Io(error.to_string()))
}

/// `rule-007` for 7. Numbers past 999 keep all their digits.
pub fn padded_id(number: u32) -> String {
    format!("rule-{number:03}")
}

/// Runs the migration before a caller loads the rules to add one. A problem file is not an
/// error here: the caller's own load reports it.
pub fn ensure_migrated(rules_path: &Path) -> CoreResult<()> {
    migrate_rules_file(rules_path).map(|_| ())
}

/// Hands out the next id and saves the counter first, so a number is never used twice, even
/// after the rule that held it is deleted. `existing` guards against a hand-edited collision.
pub fn allocate_rule_id(rules_path: &Path, existing: &[String]) -> CoreResult<String> {
    // Never migrates: an older file keeps its ids until the enforcer's startup migration, which
    // takes the larger of this counter and its own count, so no handed-out number is reused.
    let _lock = lock(rules_path)?;
    let migrated = read_counter(rules_path).is_some_and(|counter| counter.migrated);
    let mut number = read_next_rule_number(rules_path).unwrap_or(1).max(1);
    while existing.iter().any(|id| *id == padded_id(number)) {
        number += 1;
    }
    write_counter(rules_path, number + 1, migrated)?;
    Ok(padded_id(number))
}

/// `rules.pass-state.json` becomes `rules.pass-state.pre-v1-migration.json`.
pub fn state_backup_path(state_path: &Path) -> PathBuf {
    state_path.with_extension("pre-v1-migration.json")
}

fn copy_once(from: &Path, backup: &Path) -> CoreResult<()> {
    if backup.exists() || !from.exists() {
        return Ok(());
    }
    let name = backup.file_name().and_then(|value| value.to_str()).unwrap_or("backup");
    let temp = backup.with_file_name(format!(".{name}.tmp"));
    fs::copy(from, &temp).map_err(|error| CoreError::Io(error.to_string()))?;
    fs::rename(&temp, backup).map_err(|error| CoreError::Io(error.to_string()))
}

/// The three files that hold per rule state keyed by rule id.
fn state_paths(rules_path: &Path) -> [PathBuf; 3] {
    [pass_state::state_path(rules_path), usage_state::state_path(rules_path), proof_state_path(rules_path)]
}

/// Moves each entry to its new id. An entry for a rule that no longer exists is dropped when its
/// key is now some other rule's id, so no rule inherits state that was never its own.
fn remap<V>(old: std::collections::BTreeMap<String, V>, map: &HashMap<String, String>, fix: impl Fn(&mut V, &str)) -> std::collections::BTreeMap<String, V> {
    let fresh: Vec<&String> = map.values().collect();
    let mut moved = std::collections::BTreeMap::new();
    for (key, mut value) in old {
        match map.get(&key) {
            Some(new_id) => {
                fix(&mut value, new_id);
                moved.insert(new_id.clone(), value);
            }
            None if fresh.contains(&&key) => {}
            None => {
                moved.insert(key, value);
            }
        }
    }
    moved
}

/// Rewrites the state files from their one-time backups, so running this twice (after a crash)
/// gives the same result and never remaps an id twice. A state file that cannot be read is left
/// untouched; the callers already refuse to act on it.
fn remap_states(rules_path: &Path, map: &HashMap<String, String>) -> CoreResult<()> {
    let [pass_path, usage_path, proof_path] = state_paths(rules_path);
    let source = state_backup_path(&pass_path);
    if let Ok(mut file) = pass_state::load(&source) {
        if source.exists() {
            let passes = remap(file.passes.drain().collect(), map, |pass, id| pass.rule_id = id.to_string());
            file.passes = passes.into_iter().collect();
            pass_state::save(&pass_path, &file)?;
        }
    }
    let source = state_backup_path(&usage_path);
    if let Ok(mut file) = usage_state::load(&source) {
        if source.exists() {
            let rules = remap(file.rules.drain().collect(), map, |usage, id| usage.rule_id = id.to_string());
            file.rules = rules.into_iter().collect();
            usage_state::save(&usage_path, &file)?;
        }
    }
    let source = state_backup_path(&proof_path);
    if let Ok(mut file) = load_proof_state(&source) {
        if source.exists() {
            file.unseal_requests = remap(std::mem::take(&mut file.unseal_requests), map, |_, _| {});
            file.password_tries = remap(std::mem::take(&mut file.password_tries), map, |_, _| {});
            save_proof_state(&proof_path, &file)?;
        }
    }
    Ok(())
}

/// Runs the migration for the rules file at `rules_path`. It is safe to call on every start:
/// once the counter file exists nothing is touched again. The backup is written before any
/// rewrite, the rewrite is atomic, and the counter is saved last, so a crash leaves either the
/// old file or the migrated one readable and the next start finishes the job.
pub fn migrate_rules_file(rules_path: &Path) -> CoreResult<MigrationOutcome> {
    if !rules_path.exists() {
        return Ok(MigrationOutcome::Missing);
    }
    let _lock = lock(rules_path)?;
    let bytes = fs::read(rules_path).map_err(|error| CoreError::Io(error.to_string()))?;
    if bytes.iter().all(|byte| byte.is_ascii_whitespace()) {
        return Ok(MigrationOutcome::Empty);
    }
    let counter = read_counter(rules_path);
    if counter.as_ref().is_some_and(|counter| counter.migrated) {
        return Ok(MigrationOutcome::AlreadyMigrated);
    }
    let backup = rules_path.with_file_name(BACKUP_NAME);
    // After a crash the backup is the untouched original; every step below works from it.
    let source = if backup.exists() { fs::read(&backup).map_err(|error| CoreError::Io(error.to_string()))? } else { bytes };
    let mut store = match NativeStore::from_bytes(&source) {
        Ok(store) => store,
        Err(error) => return Ok(MigrationOutcome::Corrupt(error.to_string())),
    };
    copy_once(rules_path, &backup)?;
    for path in state_paths(rules_path) {
        copy_once(&path, &state_backup_path(&path))?;
    }
    let names: Vec<String> = store.rules.iter().map(|rule| rule.name.clone()).collect();
    let mut map = HashMap::new();
    for (index, (rule, name)) in store.rules.iter_mut().zip(clean_names(&names)).enumerate() {
        let new_id = padded_id(index as u32 + 1);
        map.insert(std::mem::replace(&mut rule.id, new_id.clone()), new_id);
        rule.name = name;
    }
    // Order: backups, then the rules, then the state, then the counter that marks it done.
    save(rules_path, &store)?;
    remap_states(rules_path, &map)?;
    // Numbers already handed out before the migration are never reused.
    let kept = counter.map_or(1, |counter| counter.next_rule_number);
    write_counter(rules_path, (store.rules.len() as u32 + 1).max(kept), true)?;
    Ok(MigrationOutcome::Migrated { rules: store.rules.len(), backup })
}
