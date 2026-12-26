//! Layout rules of the changed files, plus the tests that the word checks were split without
//! losing any check and that the usage day store files keep to the layout rules.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::{crate_root, workspace};

fn git(args: &[&str]) -> String {
    let output = Command::new("git").args(args).current_dir(workspace()).output().expect("git runs");
    String::from_utf8_lossy(&output.stdout).to_string()
}

fn packages(lock: &str) -> usize {
    lock.lines().filter(|line| *line == "[[package]]").count()
}

fn snake_case(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

fn files_under(folder: &Path, extensions: &[&str], out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap().flatten() {
        let path = entry.path();
        let skip = path.file_name().is_some_and(|n| n == "target");
        if path.is_dir() && !skip {
            files_under(&path, extensions, out);
        } else if path.extension().is_some_and(|e| extensions.contains(&e.to_str().unwrap_or(""))) {
            out.push(path);
        }
    }
}

/// Everything that breaks the layout rules or touches a protected path.
pub fn layout_problems() -> Vec<String> {
    let root = crate_root();
    let mut problems = Vec::new();
    let mut code = Vec::new();
    files_under(&root, &["rs"], &mut code);
    let mut per_folder: BTreeMap<PathBuf, usize> = BTreeMap::new();
    for file in &code {
        let text = std::fs::read_to_string(file).unwrap();
        let shown = file.strip_prefix(&root).unwrap().display().to_string();
        if text.lines().count() > 349 {
            problems.push(format!("{shown}: {} lines, at most 349", text.lines().count()));
        }
        let stem = file.file_stem().unwrap().to_str().unwrap();
        if !snake_case(stem) {
            problems.push(format!("{shown}: the name is not snake_case"));
        }
        *per_folder.entry(file.parent().unwrap().to_path_buf()).or_default() += 1;
    }
    for (folder, count) in &per_folder {
        if *count > 8 {
            problems.push(format!("{}: {count} code files, at most 8", folder.strip_prefix(&root).unwrap().display()));
        }
    }
    if per_folder[&root.join("src")] != 8 {
        problems.push(format!("voice_rs/src holds {} files, exactly 8 are kept", per_folder[&root.join("src")]));
    }
    let main_lines = std::fs::read_to_string(root.join("src/main.rs")).unwrap().lines().count();
    if main_lines != 348 {
        problems.push(format!("voice_rs/src/main.rs has {main_lines} lines, it stays at 348"));
    }
    for line in git(&["status", "--porcelain", "-uall", "--", "voice_rs/src"]).lines().filter(|l| l.starts_with("??")) {
        let path = line[3..].trim();
        let allowed = ["voice_rs/src/dialog/spec/", "voice_rs/src/dialog/candidates/", "voice_rs/src/conversation/footer/", "voice_rs/src/app_catalog/", "voice_rs/src/playbook/", "voice_rs/src/teacher/", "voice_rs/src/spoken_wording/", "voice_rs/src/dialog/rule_form/", "voice_rs/src/dialog/rule_edit/", "voice_rs/src/conversation/rule_footer/", "voice_rs/src/dialog/usage_answers/", "voice_rs/src/dialog/quick_add/", "voice_rs/src/times_and_lists/", "voice_rs/src/dialog/model_calls/"];
        // The two files renamed for the rule words (a plain move shows as new until it is saved).
        let renamed = ["voice_rs/src/dialog/rule_draft.rs", "voice_rs/src/dialog/actions/apply_rule.rs"];
        if !allowed.iter().any(|folder| path.starts_with(folder)) && !renamed.contains(&path) {
            problems.push(format!("{path}: new code lives in one of {allowed:?}"));
        }
    }
    if packages(&std::fs::read_to_string(workspace().join("Cargo.lock")).unwrap()) != packages(&git(&["show", "HEAD:Cargo.lock"])) {
        problems.push("Cargo.lock gained or lost a package".to_string());
    }
    let protected = ["src/blocker-extension", "src/page-regions/regions.mjs", "enforcers", "daemon/src/page_facts.rs"];
    for path in protected {
        let changed = git(&["status", "--porcelain", "--", path]);
        if !changed.trim().is_empty() {
            problems.push(format!("protected path {path} changed: {}", changed.trim()));
        }
    }
    let mut text_files = Vec::new();
    files_under(&root, &["rs", "md", "toml", "tsv"], &mut text_files);
    for file in text_files {
        let text = std::fs::read_to_string(&file).unwrap();
        if text.contains('\u{2014}') || text.contains('\u{2013}') {
            problems.push(format!("{}: an em or en dash", file.strip_prefix(&root).unwrap().display()));
        }
    }
    problems
}

fn line_count(path: &Path) -> usize {
    std::fs::read_to_string(path).unwrap_or_else(|_| panic!("{} is missing", path.display())).lines().count()
}

#[test]
fn word_checks_split_keeps_every_check_and_stays_in_caps() {
    let folder = crate_root().join("tests/dialogue_spec/word_checks");
    assert!(!crate_root().join("tests/dialogue_spec/word_checks.rs").exists(), "the old word_checks.rs is still there");
    let parts: [(&str, &[&str]); 4] = [
        ("mod.rs", &["pub fn crate_root", "pub use approved_sentences::old_sentence_problems", "pub use layout_rules::layout_problems", "reply_problems, reworded_source"]),
        ("approved_sentences.rs", &["pub const APPROVED", "pub fn old_sentence_problems", "old_sentences.tsv"]),
        ("reply_text.rs", &["fn the_capability_answer_uses_only_canonical_words_and_no_rule_example", "pub fn sentence_count", "fn call_sites", "pub fn reply_problems", "pub fn reworded_source"]),
        ("layout_rules.rs", &["pub fn layout_problems", "fn snake_case", "fn files_under", "fn packages"]),
    ];
    for (name, wanted) in parts {
        let path = folder.join(name);
        let text = std::fs::read_to_string(&path).unwrap_or_else(|_| panic!("{name} is missing"));
        assert!(text.lines().count() <= 349, "{name} has {} lines, at most 349", text.lines().count());
        for item in wanted {
            assert!(text.contains(item), "{name} lost `{item}`");
        }
    }
    assert_eq!(super::approved_sentences::APPROVED.len(), 40,"an approved sentence was lost in the move");
    let main = std::fs::read_to_string(crate_root().join("tests/dialogue_spec/main.rs")).unwrap();
    for call in ["old_sentence_problems()", "reply_problems()", "layout_problems()", "reworded_source()"] {
        assert!(main.contains(&format!("word_checks::{call}")), "main.rs no longer runs {call}");
    }
    assert_eq!(line_count(&crate_root().join("src/main.rs")), 348, "voice_rs/src/main.rs stays at 348");
    let mut top = Vec::new();
    for entry in std::fs::read_dir(crate_root().join("src")).unwrap().flatten() {
        if entry.path().extension().is_some_and(|e| e == "rs") {
            top.push(entry.path());
        }
    }
    assert_eq!(top.len(), 8, "voice_rs/src keeps exactly 8 files");
    println!("word checks split keeps every check and stays in caps: ok");
}

#[test]
fn usage_day_store_files_stay_in_caps_and_off_protected_paths() {
    let repo = workspace();
    for capped in ["cli/src/services/enforcement_loop.rs", "cli/src/services/usage_tracker.rs", "daemon/src/evaluate.rs", "daemon/src/server.rs"] {
        let lines = line_count(&repo.join(capped));
        assert!(lines <= 349, "{capped} has {lines} lines, at most 349");
    }
    let new_folders = [
        ("core/src/services/usage_days", vec!["mod.rs", "atomic_write.rs", "day_record.rs", "day_store.rs"]),
        ("cli/src/services/usage_clock", vec!["mod.rs", "daemon_site.rs", "screen_lock.rs", "tick_credit.rs", "write_gate.rs", "tick_recorder.rs"]),
    ];
    for (folder, names) in new_folders {
        let mut found = Vec::new();
        files_under(&repo.join(folder), &["rs"], &mut found);
        assert!(found.len() <= 8, "{folder} holds {} code files, at most 8", found.len());
        for name in names {
            assert!(repo.join(folder).join(name).is_file(), "{folder}/{name} is missing");
        }
        for file in found {
            let lines = line_count(&file);
            assert!(lines <= 349, "{} has {lines} lines, at most 349", file.display());
            assert!(snake_case(file.file_stem().unwrap().to_str().unwrap()), "{} is not snake_case", file.display());
        }
    }
    for added in ["daemon/src/site_routes/usage_site/active_site.rs", "daemon/src/live_cache/usage_log/page_log.rs"] {
        let lines = line_count(&repo.join(added));
        assert!(lines <= 349, "{added} has {lines} lines, at most 349");
    }
    for folder in ["daemon/src/site_routes", "daemon/src/live_cache"] {
        let mut found = Vec::new();
        files_under(&repo.join(folder), &["rs"], &mut found);
        let direct = found.iter().filter(|file| file.parent() == Some(repo.join(folder).as_path())).count();
        assert!(direct <= 12, "{folder} holds {direct} code files directly");
    }
    for path in ["src/blocker-extension", "daemon/src/page_facts.rs"] {
        let changed = git(&["status", "--porcelain", "--", path]);
        assert!(changed.trim().is_empty(), "protected path {path} changed: {}", changed.trim());
    }
    println!("usage day store files stay in caps and off protected paths: ok");
}

/// AC-012: the usage card and answer files stay in caps and in their folders, and `card_flow.rs`
/// is not touched (it sits at 349 lines).
#[test]
fn usage_card_files_stay_in_caps_and_card_flow_does_not_grow() {
    let repo = workspace();
    let folders = [
        ("ui/src/native/inline_rules/usage_card", vec!["mod.rs", "usage_layout.rs", "usage_rows.rs", "usage_fixtures.rs"]),
        ("voice_rs/src/dialog/usage_answers", vec!["mod.rs", "card_payload.rs", "card_picks.rs"]),
    ];
    for (folder, names) in folders {
        let mut found = Vec::new();
        files_under(&repo.join(folder), &["rs"], &mut found);
        assert!(found.len() <= 8, "{folder} holds {} code files, at most 8", found.len());
        for name in names {
            assert!(repo.join(folder).join(name).is_file(), "{folder}/{name} is missing");
        }
        for file in found {
            let lines = line_count(&file);
            assert!(lines <= 349, "{} has {lines} lines, at most 349", file.display());
        }
    }
    assert!(line_count(&repo.join("ui/src/native/card_flow.rs")) <= 349, "card_flow.rs is over 349 lines");
    let changed = git(&["status", "--porcelain", "--", "ui/src/native/card_flow.rs"]);
    assert!(changed.trim().is_empty(), "card_flow.rs gained lines: {}", changed.trim());
    let wording = std::fs::read_to_string(repo.join("voice_rs/dialogue/maeve.toml")).unwrap();
    assert!(wording.contains("\n[usage]\n"), "the usage wording lives in a [usage] section of maeve.toml");
    println!("usage card files stay in caps and card_flow does not grow: ok");
}
