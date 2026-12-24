//! AC-014 and AC-015 of `local-model-pick`: no test of this piece loads a real model or names the
//! real models folder, and the piece keeps the size, folder, dash, lock file and protected path rules.

use super::{git, is_code, lock_packages, root};
use std::fs;
use std::path::PathBuf;

/// The folders whose code this piece adds or changes.
const CRATES: [&str; 4] = ["ui", "voice_rs", "cli", "tests/ui"];

/// The test files of this piece: a folder of voice tests, and the strip and probe tests.
const TESTS: [&str; 3] = ["voice_rs/tests/local_model_pick", "ui/src/native/model_strip/strip_shown_tests.rs", "ui/src/pill_probes/page_scenes.rs"];

fn files_under(path: &str) -> Vec<PathBuf> {
    let (mut out, mut todo) = (Vec::new(), vec![root().join(path)]);
    while let Some(p) = todo.pop() {
        if p.is_dir() {
            todo.extend(fs::read_dir(&p).unwrap().flatten().map(|e| e.path()));
        } else if is_code(&p) {
            out.push(p);
        }
    }
    out
}

/// Every code file changed or added in these folders compared with main, plus the unsaved ones.
fn changed_code() -> Vec<String> {
    let changed = git(&[&["diff", "--name-only", "main", "--"][..], &CRATES[..]].concat());
    let fresh = git(&[&["ls-files", "--others", "--exclude-standard", "--"][..], &CRATES[..]].concat());
    let mut files: Vec<String> = changed.lines().chain(fresh.lines()).map(str::to_string).filter(|f| is_code(&root().join(f))).collect();
    files.sort();
    files.dedup();
    files
}

/// AC-014: the tests run on made-up folders and a stand-in worker, and name nothing real.
pub fn no_real_model_or_real_folder() {
    // The places the real models and settings live in, written in two halves so this file names none of them.
    let real = [
        ["Application", " Support/Leko"].concat(), ["Library/", "Application Support"].concat(), ["~/", "Library"].concat(),
        ["dirs::", "data_dir"].concat(), ["dirs::", "home_dir"].concat(), ["$", "HOME"].concat(), ["/Us", "ers/"].concat(),
        ["launch", "ctl"].concat(), ["glide-eval", "-cli"].concat(), ["~/", "bin"].concat(),
    ];
    let mut seen = 0;
    for path in TESTS.iter().flat_map(|t| files_under(t)) {
        let text = fs::read_to_string(&path).unwrap();
        seen += 1;
        for (n, line) in text.lines().enumerate() {
            let at = format!("{}:{}", path.display(), n + 1);
            for bad in &real {
                assert!(!line.contains(bad.as_str()), "{at} reaches for a real place ({bad}): {line}");
            }
            // A worker in a test is always the stand-in script; a settings file is always in the temp folder.
            if line.contains("GlideWorker::new(") {
                assert!(line.contains("script"), "{at} starts a worker that is not the stand-in script: {line}");
            }
            if line.contains("pill-config.json") && !line.trim_start().starts_with("//") {
                assert!(line.contains("root.path()"), "{at} names a settings file outside the temp folder: {line}");
            }
        }
    }
    assert!(seen >= 7, "only {seen} test files were found");
    // The made-up world: a temp folder, swapped places, no real catalog.
    let lab = fs::read_to_string(root().join("voice_rs/tests/local_model_pick/lab.rs")).unwrap();
    assert!(lab.contains("tempfile::tempdir()") && lab.contains("use_where(Some(Where"), "lab.rs no longer builds a temp world");
}

/// AC-015: the size, folder, dash, deleted file, lock file, protected path and cited test rules.
pub fn size_folder_dash_and_protected_path_rules() {
    let root = root();
    let files = changed_code();
    for needed in [
        "model_strip/local_pick/bar_rows.rs", "model_strip/local_pick/picked_added.rs", "model_choice/picked_model.rs", "src/workers.rs",
        "tests/local_model_pick/main.rs", "cli/src/daily_driver/pill_config.rs", "pill_probes/page_scenes.rs", "model_strip/strip_shown_tests.rs",
    ] {
        assert!(files.iter().any(|f| f.ends_with(needed)), "{needed} was not found among the touched files: {files:?}");
    }
    for file in &files {
        let text = fs::read_to_string(root.join(file)).unwrap();
        assert!(text.lines().count() <= 349, "{file} has {} lines", text.lines().count());
        assert!(!text.contains('\u{2014}') && !text.contains('\u{2013}'), "{file} has an em or en dash");
    }
    let mut folders: Vec<PathBuf> = files.iter().map(|f| root.join(f).parent().unwrap().to_path_buf()).collect();
    folders.sort();
    folders.dedup();
    for folder in &folders {
        let count = fs::read_dir(folder).unwrap().flatten().filter(|e| is_code(&e.path())).count();
        assert!(count <= 8, "{} holds {count} code files (more than 8)", folder.display());
    }
    // No file is deleted but the capsule's drawing file, which became the strip's, while its new home exists.
    let status = git(&["diff", "--name-status", "--no-renames", "main"]);
    for line in status.lines().filter(|l| l.starts_with('D')) {
        let gone = line[1..].trim();
        let kept = gone == "ui/src/native/thread/corner_capsule.rs" && root.join("ui/src/native/model_strip/strip_layers.rs").is_file();
        assert!(kept, "a file was deleted: {gone}");
    }
    let before = lock_packages(&git(&["show", "main:Cargo.lock"]));
    let now = lock_packages(&fs::read_to_string(root.join("Cargo.lock")).unwrap());
    let added: Vec<&String> = now.iter().filter(|p| !before.contains(p)).collect();
    assert!(!before.is_empty() && added.is_empty(), "Cargo.lock gained packages: {added:?}");
    let protected = [
        "src/blocker-extension", "src/page-regions/regions.mjs", "daemon/src/page_facts.rs", "glide/src/msi", "glide/src/prompt.rs",
        "glide/src/types.rs", "glide/src/tokenizer.rs", "glide/src/model_store.rs", "glide/src/pass_k/prompts.rs", "glide/src/pass_k/stages.rs",
        "glide/src/bin/glide_cpu_bench/manifest.rs", "glide/src/q8_gates/self_contained.rs", "ui/Cargo.toml",
    ];
    let changed = git(&[&["diff", "--name-only", "main", "--"][..], &protected[..]].concat());
    let fresh = git(&[&["ls-files", "--others", "--exclude-standard", "--"][..], &protected[..]].concat());
    assert!(changed.trim().is_empty() && fresh.trim().is_empty(), "protected paths touched: {changed} {fresh}");
    // Every test this piece's contract cites exists, in its file or in a module file beside a test `main.rs`.
    let text = fs::read_to_string(root.join(".agent/contracts/local-model-pick.md")).unwrap();
    let mut checked = 0;
    for line in text.lines().filter_map(|l| l.trim().strip_prefix("- evidence: ")) {
        let (file, name) = line.split_once(" \"").unwrap_or_else(|| panic!("odd evidence line {line}"));
        let needle = format!("fn {}(", name.trim_end_matches('"'));
        let path = root.join(file);
        let mut sources = vec![fs::read_to_string(&path).unwrap_or_else(|_| panic!("{file} is gone"))];
        if file.ends_with("/main.rs") && file.contains("/tests/") {
            sources.extend(files_under(path.parent().unwrap().strip_prefix(&root).unwrap().to_str().unwrap()).into_iter().map(|p| fs::read_to_string(p).unwrap()));
        }
        assert!(sources.iter().any(|s| s.contains(&needle)), "local-model-pick: {file} no longer has the test {line}");
        checked += 1;
    }
    assert_eq!(checked, 15, "the contract names 15 tests");
}
