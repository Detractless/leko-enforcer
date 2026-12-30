//! The capability list, the edit gate table and the checked callers of the pass and usage saves.
//! Each named test prints its name when it passes.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use leko_core::domain::ChangeDirection;
use leko_core::spec_lock::{self, capability_list, gate_rows, kinds, ROW_COUNT};

const KINDS_SOURCE: &str = include_str!("../src/store/spec_lock/kinds.rs");

/// "the capability list names every variant and has no catch all arm"
#[test]
fn the_capability_list_names_every_variant_and_has_no_catch_all_arm() {
    let counts: Vec<(&str, usize)> = capability_list().iter().map(|part| (part.name, part.kinds.len())).collect();
    let want = [("targets", 7), ("schedules", 4), ("usage", 2), ("seals", 10), ("passes", 2), ("penalty", 2), ("directions", 4), ("decisions", 3)];
    assert_eq!(counts, want);
    for part in capability_list() {
        let mut names = part.kinds.clone();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), part.kinds.len(), "{} repeats a name", part.name);
    }
    // The name functions are exhaustive matches: a catch-all arm would let a new variant in
    // without a decision, so none may appear in the file that names them.
    let catch_all: Vec<&str> = KINDS_SOURCE.lines().filter(|line| line.trim_start().starts_with("_ =>")).collect();
    assert!(catch_all.is_empty(), "a catch-all arm in kinds.rs: {catch_all:?}");
    assert_eq!(kinds::seal_samples().len(), 10);
    println!("the capability list names every variant and has no catch all arm: ok");
}

/// "the edit gate table has eighty rows and matches allow edit"
#[test]
fn the_edit_gate_table_has_eighty_rows_and_matches_allow_edit() {
    let rows = gate_rows();
    assert_eq!(rows.len(), ROW_COUNT);
    assert_eq!(ROW_COUNT, 80);
    for row in rows.iter().filter(|row| row.direction == ChangeDirection::Tighten) {
        assert_eq!(row.decision, leko_core::domain::EditDecision::Allowed, "{}", row.line());
    }
    // Pinned by hand from the rules: seal, answer with no proof, answer with the proof met.
    let pinned = [
        ("no_seal", "allowed", "allowed"),
        ("countdown", "blocked", "allowed"),
        ("queued_delay", "queued", "queued"),
        ("typing", "blocked", "allowed"),
        ("task", "blocked", "allowed"),
        ("edit_window", "blocked", "allowed"),
        ("active_schedule", "blocked", "allowed"),
        ("partner_password", "blocked", "allowed"),
        ("restart", "blocked", "allowed"),
        ("custom_verifier", "blocked", "allowed"),
    ];
    for direction in ["weaken", "pause", "delete"] {
        for (seal, unmet, met) in pinned {
            for (is_met, want) in [(false, unmet), (true, met)] {
                let line = format!("{direction} {seal} {} {want}", if is_met { "met" } else { "unmet" });
                assert!(rows.iter().any(|row| row.line() == line), "missing row: {line}");
            }
        }
    }
    let tighten = rows.iter().filter(|row| row.direction == ChangeDirection::Tighten).count();
    assert_eq!(tighten, 20);
    println!("the edit gate table has eighty rows and matches allow edit: ok");
}

/// Every repo source file under a crate's src folder, skipping build output and test folders.
fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if path.is_dir() {
            if name != "tests" && !name.starts_with("target") && name != "node_modules" {
                sources(&path, out);
            }
        } else if name.ends_with(".rs") {
            out.push(path);
        }
    }
}

fn caller_counts() -> BTreeMap<String, usize> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("repo root");
    let mut files = Vec::new();
    for entry in fs::read_dir(root).unwrap().flatten() {
        let src = entry.path().join("src");
        if src.is_dir() {
            sources(&src, &mut files);
        }
    }
    let tokens = ["save_pass_state", "save_usage_state", "reset_engagement", "allow_edit"];
    let mut counts = BTreeMap::new();
    for file in files {
        let Ok(text) = fs::read_to_string(&file) else { continue };
        let relative = file.strip_prefix(root).unwrap().to_string_lossy().to_string();
        for token in tokens {
            let calls = text
                .lines()
                .filter(|line| !line.trim_start().starts_with("//") && !line.contains(&format!("fn {token}")))
                .map(|line| line.matches(&format!("{token}(")).count())
                .sum::<usize>();
            if calls > 0 {
                counts.insert(format!("{relative} {token}"), calls);
            }
        }
    }
    counts
}

/// "pass and usage saves have only the checked callers"
#[test]
fn pass_and_usage_saves_have_only_the_checked_callers() {
    let checked: BTreeMap<String, usize> = [
        ("cli/src/commands/proofs/gather.rs allow_edit", 2),
        ("cli/src/commands/proofs/request_pass.rs reset_engagement", 1),
        ("cli/src/commands/proofs/request_pass.rs save_pass_state", 1),
        ("cli/src/commands/proofs/request_pass.rs save_usage_state", 1),
        ("cli/src/services/usage_tracker.rs reset_engagement", 1),
        ("cli/src/services/usage_tracker.rs save_pass_state", 1),
        ("cli/src/services/usage_tracker.rs save_usage_state", 1),
        ("core/src/domain/edit_gate.rs allow_edit", 2),
        ("core/src/domain/seal_eval/queued_apply.rs allow_edit", 1),
        ("core/src/seal_gate/gated_change.rs allow_edit", 1),
        ("core/src/seal_gate/rule_replace.rs allow_edit", 1),
        ("core/src/store/spec_lock/gate_table.rs allow_edit", 1),
        ("voice_rs/src/custom_rules/pack_change.rs allow_edit", 1),
        ("voice_rs/src/dialog/actions/undo_step.rs allow_edit", 1),
        ("voice_rs/src/dialog/applied_edit.rs allow_edit", 1),
        ("voice_rs/src/dialog/rule_edit/description_edit.rs allow_edit", 1),
        ("voice_rs/src/dialog/rule_edit/staged_edits.rs allow_edit", 1),
        ("voice_rs/src/dialog/setup/rule_view.rs allow_edit", 1),
        ("voice_rs/src/dialog/spec/dialogue_flow/true_ladder/add_pass.rs allow_edit", 1),
        ("voice_rs/src/seal_gate/pass_grant.rs reset_engagement", 1),
        ("voice_rs/src/seal_gate/pass_grant.rs save_pass_state", 1),
        ("voice_rs/src/seal_gate/pass_grant.rs save_usage_state", 1),
    ]
    .into_iter()
    .map(|(name, count)| (name.to_string(), count))
    .collect();
    let found = caller_counts();
    let unlisted: Vec<_> = found.iter().filter(|(name, count)| checked.get(*name) != Some(*count)).collect();
    assert!(unlisted.is_empty(), "callers that are not in the checked list: {unlisted:?}");
    let missing: Vec<_> = checked.keys().filter(|name| !found.contains_key(*name)).collect();
    assert!(missing.is_empty(), "checked callers that are gone: {missing:?}");
    println!("pass and usage saves have only the checked callers: ok");
}

/// The 7 parts core owns match the policy file; a mismatch names the part and prints its new hash.
#[test]
fn the_core_hashes_match_the_policy_file() {
    let policy = spec_lock::compiled();
    assert_eq!(policy.spec_version, "2026.12.27");
    let wrong = spec_lock::mismatches(policy, &spec_lock::core_hashes());
    assert!(wrong.is_empty(), "paste these into docs/spec/teacher_policy.toml: {wrong:?}");
}
