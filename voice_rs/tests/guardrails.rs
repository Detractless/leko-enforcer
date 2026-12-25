use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

fn scan_dir(dir: &Path, failures: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut file_count = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if matches!(name, "__pycache__" | "target" | ".git") {
            continue;
        }
        if path.is_dir() {
            scan_dir(&path, failures);
        } else if path.is_file() {
            file_count += 1;
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
            if matches!(ext, "rs" | "py" | "md" | "toml") {
                if let Ok(text) = fs::read_to_string(&path) {
                    if text.contains('\u{2014}') || text.contains('\u{2013}') {
                        failures.push(format!("em/en dash in {}", path.display()));
                    }
                    if matches!(ext, "rs" | "py") && text.lines().count() >= 350 {
                        failures.push(format!("file {} >= 350 lines", path.display()));
                    }
                }
            }
        }
    }
    if file_count > 8 {
        failures.push(format!("dir {} has {file_count} files (> 8)", dir.display()));
    }
}

#[test]
fn voice_protected_paths_and_structure_limits_hold() {
    let root = repo_root();
    let protected = ["src/blocker-extension", "src/page-regions/regions.mjs", "enforcers"];
    let diff = Command::new("git")
        .args(["-C", root.to_str().unwrap(), "diff", "--name-only", "main", "--"])
        .args(protected)
        .output()
        .unwrap();
    assert!(diff.status.success());
    let out = String::from_utf8_lossy(&diff.stdout);
    let allowed = [
        "src/blocker-extension/background.js",
        "src/blocker-extension/manifest.json",
        "src/blocker-extension/ui/snail-loader.js",
        "src/blocker-extension/inspection_curtain.js",
        "src/blocker-extension/content.js",
    ];
    let extra: Vec<&str> = out.lines().filter(|line| !allowed.contains(line)).collect();
    assert!(extra.is_empty(), "protected paths modified: {extra:?}");

    let mut failures = Vec::new();
    scan_dir(&root.join("voice_rs"), &mut failures);
    assert!(failures.is_empty(), "guardrail failures: {failures:?}");
}

fn git(root: &Path, args: &[&str]) -> String {
    let out = Command::new("git").args(["-C", root.to_str().unwrap()]).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?} failed");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// The name and version of every package in a lock file.
fn lock_packages(lock: &str) -> Vec<String> {
    lock.split("[[package]]").skip(1).map(|p| p.lines().filter(|l| l.starts_with("name = ") || l.starts_with("version = ")).collect::<Vec<_>>().join(" ")).collect()
}

/// Nothing under the protected folders differs from main, and the lock file has no new package.
fn assert_protected_paths_and_lock_unchanged(root: &Path) {
    // glide/src/msi left this list when gen1-consolidation decision 1a lifted its guard (as in glide/tests/guardrails.rs).
    let protected = ["src/blocker-extension"];
    let changed = git(root, &[&["diff", "--name-only", "main", "--"][..], &protected[..]].concat());
    let added = git(root, &[&["ls-files", "--others", "--exclude-standard", "--"][..], &protected[..]].concat());
    assert!(changed.trim().is_empty() && added.trim().is_empty(), "protected paths touched: {changed} {added}");
    let before = lock_packages(&git(root, &["show", "main:Cargo.lock"]));
    let now = lock_packages(&fs::read_to_string(root.join("Cargo.lock")).unwrap());
    // harvest-kroko-and-alkove adds exactly one package: the pure Rust Kroko decoder.
    let approved = "name = \"msi-kroko-stt\" version = \"0.1.0\"";
    let new_packages: Vec<&String> = now.iter().filter(|p| !before.contains(p) && p.as_str() != approved).collect();
    assert!(!before.is_empty() && new_packages.is_empty(), "Cargo.lock gained packages: {new_packages:?}");
}

/// AC-013 of `bluetooth-reply-audio`: the protected folders are unchanged, the lock file gained
/// no package, and the new code keeps the size, folder and dash rules.
#[test]
fn bluetooth_output_keeps_protected_paths_and_layout_rules() {
    let root = repo_root();
    assert_protected_paths_and_lock_unchanged(&root);

    // The feature folder holds exactly its five files, and nothing new sits loose in voice_rs/src.
    let names = |dir: &Path| -> Vec<String> {
        let mut found: Vec<String> = fs::read_dir(dir).unwrap().flatten().filter(|e| e.path().is_file()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        found.sort();
        found
    };
    let source = root.join("voice_rs/src");
    assert_eq!(names(&source.join("bluetooth_output")), ["device_lookup.rs", "mic_choice.rs", "mod.rs", "wake_tone.rs", "warm_window.rs"]);
    assert_eq!(names(&source).len(), 8, "voice_rs/src must stay at 8 files: {:?}", names(&source));

    // Every new or touched code file is under 350 lines and has no long dash.
    let touched = [
        "src/audio.rs", "src/main.rs", "src/lib.rs",
        "src/bluetooth_output/device_lookup.rs", "src/bluetooth_output/mic_choice.rs", "src/bluetooth_output/mod.rs",
        "src/bluetooth_output/wake_tone.rs", "src/bluetooth_output/warm_window.rs",
        "tests/guardrails.rs", "tests/bluetooth_output/main.rs", "tests/bluetooth_output/mic_choice.rs",
        "tests/bluetooth_output/reply_wait.rs", "tests/bluetooth_output/stop_then_press.rs", "tests/bluetooth_output/wake_tone.rs",
    ];
    for file in touched {
        let text = fs::read_to_string(root.join("voice_rs").join(file)).unwrap_or_else(|_| panic!("{file} is missing"));
        assert!(text.lines().count() < 350, "{file} has {} lines", text.lines().count());
        assert!(!text.contains('\u{2014}') && !text.contains('\u{2013}'), "{file} has an em or en dash");
    }

    // And the whole voice crate still passes the folder scan: 8 files a folder at most.
    let mut failures = Vec::new();
    scan_dir(&root.join("voice_rs"), &mut failures);
    assert!(failures.is_empty(), "guardrail failures: {failures:?}");
    println!("bluetooth_output_keeps_protected_paths_and_layout_rules: ok");
}

/// "the thread and menu feature keeps every size, folder, dash and protected path rule"
#[test]
fn the_thread_and_menu_feature_keeps_every_size_folder_dash_and_protected_path_rule() {
    let root = repo_root();
    assert_protected_paths_and_lock_unchanged(&root);

    // The folders the feature adds to or changes: each has at most 8 code files, every code file
    // is under 350 lines and none holds a long dash. A folder that is not there yet is skipped.
    let code = |path: &Path| path.is_file() && matches!(path.extension().and_then(|e| e.to_str()), Some("rs" | "mjs" | "js" | "py"));
    let folders = [
        "voice_rs/src", "voice_rs/src/conversation", "voice_rs/tests/conversation", "voice_rs/tests/bluetooth_output",
        "voice_rs/src/dialog/candidates", "voice_rs/tests/site_candidates",
        "ui/src", "ui/src/native", "ui/src/native/thread", "ui/src/native/footer", "ui/src/native/controller", "ui/src/pill_probes",
    ];
    let mut checked = Vec::new();
    for folder in folders {
        let Ok(entries) = fs::read_dir(root.join(folder)) else { continue };
        let files: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| code(p)).collect();
        assert!(files.len() <= 8, "{folder} holds {} code files (more than 8)", files.len());
        checked.extend(files);
    }
    for group in ["cards", "flow", "input"] {
        let node_tests = root.join("tests/ui/native").join(group);
        checked.extend(fs::read_dir(&node_tests).unwrap().flatten().map(|e| e.path()).filter(|p| {
            code(p) && p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("pill-native") && n.ends_with(".test.mjs"))
        }));
    }
    assert!(checked.iter().any(|p| p.ends_with("voice_rs/src/conversation/mod.rs")), "the voice feature folder was not scanned");
    for file in &checked {
        let text = fs::read_to_string(file).unwrap();
        assert!(text.lines().count() < 350, "{} has {} lines", file.display(), text.lines().count());
        assert!(!text.contains('\u{2014}') && !text.contains('\u{2013}'), "{} has an em or en dash", file.display());
    }
    println!("the thread and menu feature keeps every size, folder, dash and protected path rule: {} files ok", checked.len());
}

/// AC-019: "code layout and protected paths hold"
#[test]
fn code_layout_and_protected_paths_hold() {
    let root = repo_root();
    assert_protected_paths_and_lock_unchanged(&root);
    let untouched = git(&root, &["diff", "--name-only", "main", "--", "src/page-regions/regions.mjs", "enforcers", "src/blocker-extension"]);
    assert!(untouched.trim().is_empty(), "protected paths changed: {untouched}");

    // New pill code lives only in native/footer/ and native/controller/; the few files that already
    // existed may hold their small hooks, and card.rs, poll.rs and state.rs carry the rule renames.
    // The usage card adds its own folder and a few hooks into the shared card shell and thread.
    let usage = ["ui/src/native/inline_rules/card_shell/card_icons.rs", "ui/src/native/inline_rules/card_shell/shell_layers.rs", "ui/src/native/inline_rules/card_shell/shell_layout.rs", "ui/src/native/inline_rules/mod.rs", "ui/src/native/thread/bubble_layers.rs", "ui/src/native/thread/settle_bubble.rs"];
    let hooks = ["ui/src/native/app.rs", "ui/src/native/card_layers.rs", "ui/src/native/controller.rs", "ui/src/native/mod.rs", "ui/src/pill_probes/debug_hooks.rs", "ui/src/card.rs", "ui/src/daily_driver/poll.rs", "ui/src/state.rs"];
    let changed = git(&root, &["diff", "--name-only", "main", "--", "ui/src"]);
    let added = git(&root, &["ls-files", "--others", "--exclude-standard", "--", "ui/src"]);
    for file in changed.lines().chain(added.lines()).filter(|f| root.join(f).exists()) {
        let home = ["ui/src/native/footer/", "ui/src/native/controller/", "ui/src/native/term_hints/", "ui/src/native/inline_rules/usage_card/"].iter().any(|p| file.starts_with(p));
        assert!(home || hooks.contains(&file) || usage.contains(&file) || CARD_FIXES_FILES.contains(&file) || CORNER_COLUMN_FILES.contains(&file) || TIMES_AND_LISTS_FILES.contains(&file) || MODEL_PAGES_FILES.contains(&file) || RULE_DESCRIPTIONS_FILES.contains(&file), "{file} is pill code outside footer/, controller/ and term_hints/");
    }
    // The ladder work adds no package and keeps voice main.rs at its size.
    let lock = git(&root, &["diff", "main", "--", "Cargo.lock"]);
    assert!(!lock.lines().any(|l| l.starts_with("+name = ")), "Cargo.lock gained a package: {lock}");

    // card_flow.rs and voice main.rs do not grow past main.
    let lines = |text: &str| text.lines().count();
    for file in ["ui/src/native/card_flow.rs", "voice_rs/src/main.rs"] {
        let (now, before) = (lines(&fs::read_to_string(root.join(file)).unwrap()), lines(&git(&root, &["show", &format!("main:{file}")])));
        assert!(now <= before, "{file} grew from {before} to {now} lines");
    }

    // At most 349 lines a file and 8 code files a folder, in every folder the footer touches.
    let code = |path: &Path| path.is_file() && matches!(path.extension().and_then(|e| e.to_str()), Some("rs" | "mjs" | "js" | "py"));
    let folders = ["ui/src/native", "ui/src/native/footer", "ui/src/native/controller", "voice_rs/src/conversation/footer", "voice_rs/tests/pill_footer_bridge"];
    let mut checked = vec![root.join("tests/ui/native/cards/pill-native-footer.test.mjs"), root.join("tests/ui/pill-web-look/test-pill-mono-palette.mjs")];
    for folder in folders {
        let files: Vec<PathBuf> = fs::read_dir(root.join(folder)).unwrap().flatten().map(|e| e.path()).filter(|p| code(p)).collect();
        assert!(files.len() <= 8, "{folder} holds {} code files (more than 8)", files.len());
        checked.extend(files);
    }
    assert!(checked.iter().any(|p| p.ends_with("ui/src/native/footer/layout.rs")), "the footer folder was not scanned");
    for file in &checked {
        let text = fs::read_to_string(file).unwrap_or_else(|_| panic!("{} is missing", file.display()));
        assert!(text.lines().count() <= 349, "{} has {} lines", file.display(), text.lines().count());
        assert!(!text.contains('\u{2014}') && !text.contains('\u{2013}'), "{} has an em or en dash", file.display());
    }
    println!("code layout and protected paths hold: ok");
}

/// The pill files the `card-fixes` contract changes (size caps are checked by `check_structure.py`).
const CARD_FIXES_FILES: &[&str] = &[
    "ui/src/move_mode.rs", "ui/src/pill_probes/pill_scenes.rs", "ui/src/native/app.rs", "ui/src/native/card_layers.rs",
    "ui/src/native/controller.rs", "ui/src/native/controller/event_state.rs", "ui/src/native/pill_layers.rs",
    "ui/src/native/footer/app_discovery/chevron_row.rs", "ui/src/native/footer/footer_window.rs", "ui/src/native/footer/mode.rs",
    "ui/src/native/inline_rules/app_hooks.rs", "ui/src/native/inline_rules/mod.rs", "ui/src/native/inline_rules/rule_targets/mod.rs",
    "ui/src/native/inline_rules/card_shell/inner_scroll.rs", "ui/src/native/inline_rules/card_shell/shell_layers.rs",
    "ui/src/native/inline_rules/card_shell/shell_layout.rs", "ui/src/native/inline_rules/edit_cards/delete_card.rs",
    "ui/src/native/inline_rules/edit_cards/edit_layout.rs", "ui/src/native/inline_rules/edit_cards/mod.rs",
    "ui/src/native/rest_pill/grow_layers.rs", "ui/src/native/rest_pill/grow_steps.rs", "ui/src/native/rest_pill/mod.rs",
    "ui/src/native/rest_pill/pill_draw.rs", "ui/src/native/rest_pill/pill_press_tests.rs", "ui/src/native/rest_pill/pill_sizes.rs",
    "ui/src/native/rest_pill/saved_spot.rs", "ui/src/native/settings_pages/add_model/form/form_state.rs",
    "ui/src/native/settings_pages/model_layers.rs", "ui/src/native/term_hints/mod.rs", "ui/src/native/term_hints/underlines.rs",
    "ui/src/native/thread/bubble_layers.rs", "ui/src/native/thread/column_parts/mod.rs", "ui/src/native/thread/glide_scroll.rs",
];

/// The pill files the `times-and-lists` contract changes: the Time style row and the count list.
const TIMES_AND_LISTS_FILES: &[&str] = &[
    "ui/src/corner_column/open_in_place.rs", "ui/src/daily_driver/settings_refresh.rs", "ui/src/native/app.rs",
    "ui/src/native/controller/thread_actions.rs", "ui/src/native/footer/footer_window.rs", "ui/src/native/inline_rules/mod.rs",
    "ui/src/native/inline_rules/card_shell/mod.rs", "ui/src/native/inline_rules/card_shell/names_list.rs",
    "ui/src/native/inline_rules/rules_viewer/mod.rs", "ui/src/native/inline_rules/rules_viewer/viewer_layout.rs",
    "ui/src/native/inline_rules/card_shell/card_icons.rs", "ui/src/native/inline_rules/card_shell/shell_layers.rs",
    "ui/src/native/inline_rules/card_shell/shell_layout.rs", "ui/src/native/inline_rules/edit_cards/delete_card.rs",
    "ui/src/native/inline_rules/edit_cards/edit_layout.rs", "ui/src/native/inline_rules/edit_cards/mod.rs",
    "ui/src/native/inline_rules/rule_setup/mod.rs", "ui/src/native/inline_rules/rule_setup/setup_layout.rs",
    "ui/src/native/inline_rules/usage_card/usage_layout.rs",
    "ui/src/native/model_strip/strip_lists.rs", "ui/src/native/rest_pill/grow_steps.rs", "ui/src/native/rest_pill/pill_press_tests.rs",
    "ui/src/native/settings_pages/add_model/add_rows.rs", "ui/src/native/settings_pages/add_model/form/form_send.rs",
    "ui/src/native/settings_pages/model_rows.rs", "ui/src/native/settings_pages/one_model/mod.rs", "ui/src/native/settings_pages/page_layers.rs",
    "ui/src/native/settings_pages/page_rows.rs", "ui/src/native/settings_pages/page_sizes.rs", "ui/src/native/settings_pages/page_stack.rs",
    "ui/src/native/thread/column_parts/mod.rs", "ui/src/native/thread/corner_menu.rs", "ui/src/pill_probes/page_scenes.rs",
    "ui/src/pill_probes/render_check.rs", "ui/src/timer_poll.rs",
];

/// Every pill code file the model pages work adds or changes.
const MODEL_PAGES_FILES: &[&str] = &[
    "ui/src/native/model_strip/model_states.rs", "ui/src/native/settings_pages/add_model/fetch_state.rs",
    "ui/src/native/settings_pages/add_model/form/form_state.rs", "ui/src/native/settings_pages/browse_models/browse_layers.rs",
    "ui/src/native/settings_pages/browse_models/browse_rows.rs", "ui/src/native/settings_pages/browse_models/browse_send.rs",
    "ui/src/native/settings_pages/browse_models/mod.rs", "ui/src/native/settings_pages/browse_models/search_state.rs",
    "ui/src/native/settings_pages/mod.rs", "ui/src/native/settings_pages/model_layers.rs",
    "ui/src/native/settings_pages/one_model/info_lines.rs", "ui/src/native/settings_pages/one_model/link_open.rs",
    "ui/src/native/settings_pages/one_model/option_layers.rs", "ui/src/native/settings_pages/one_model/option_rows.rs",
];

/// Every pill code file the `rule-descriptions` work adds or changes.
const RULE_DESCRIPTIONS_FILES: &[&str] = &[
    "ui/src/native/inline_rules/mod.rs", "ui/src/native/inline_rules/card_shell/names_list.rs",
    "ui/src/native/inline_rules/edit_cards/edit_layout.rs", "ui/src/native/inline_rules/edit_cards/mod.rs",
    "ui/src/native/inline_rules/rules_viewer/mod.rs", "ui/src/native/inline_rules/rules_viewer/viewer_layout.rs",
    "ui/src/native/inline_rules/rules_viewer/detail_slide.rs", "ui/src/native/app.rs", "ui/src/native/controller.rs",
    "ui/src/native/inline_rules/app_hooks.rs", "ui/src/native/inline_rules/card_shell/card_icons.rs",
    "ui/src/native/inline_rules/card_shell/shell_layout.rs",
    "ui/src/pill_probes/pill_scenes.rs", "ui/src/pill_probes/page_scenes.rs", "ui/src/pill_probes/render_check.rs",
];

/// Every code file the corner column feature adds or changes.
const CORNER_COLUMN_FILES: [&str; 52] = [
    // The model strip replaced the capsule: its files and the hooks it touched.
    "ui/src/native/controller.rs", "ui/src/native/mod.rs", "ui/src/native/controller/thread_actions.rs", "ui/src/native/inline_rules/card_hooks.rs",
    "ui/src/native/model_strip/mod.rs", "ui/src/native/model_strip/strip_layers.rs", "ui/src/native/model_strip/strip_layout_tests.rs",
    "ui/src/native/model_strip/strip_lists.rs", "ui/src/native/model_strip/strip_mode_tests.rs", "ui/src/native/model_strip/strip_sizes.rs",
    "ui/src/pill_probes/controller_replay.rs", "ui/src/pill_probes/debug_hooks.rs", "ui/src/pill_probes/mod.rs", "ui/src/native/thread/reply_thumbs/reply_notes.rs",
    "ui/src/lib.rs", "ui/src/move_mode.rs", "ui/src/timer_poll.rs", "ui/src/corner_column/mod.rs", "ui/src/corner_column/placement.rs",
    "ui/src/daily_driver/settings_refresh.rs", "ui/src/native/app.rs", "ui/src/native/card_layers.rs", "ui/src/native/palette.rs",
    "ui/src/native/footer/footer_layers.rs", "ui/src/native/footer/footer_window.rs", "ui/src/native/footer/layout.rs", "ui/src/native/footer/mode.rs",
    "ui/src/native/footer/app_discovery/chevron_row.rs", "ui/src/native/inline_rules/card_shell/shell_layers.rs", "ui/src/native/inline_rules/card_shell/shell_layout.rs",
    "ui/src/native/inline_rules/edit_cards/edit_layout.rs", "ui/src/native/inline_rules/rule_targets/picker_layout.rs",
    "ui/src/native/inline_rules/rules_viewer/viewer_layout.rs", "ui/src/native/inline_rules/usage_card/usage_layout.rs", "ui/src/native/inline_rules/usage_card/usage_rows.rs",
    "ui/src/native/thread/bubble_layers.rs", "ui/src/native/thread/corner_menu.rs", "ui/src/native/thread/mod.rs",
    "ui/src/native/thread/column_parts/drawn_column.rs", "ui/src/native/thread/column_parts/mod.rs", "ui/src/native/thread/column_parts/part_backing.rs",
    "ui/src/native/thread/reply_thumbs/thumb_row.rs", "ui/src/pill_probes/render_check.rs", "ui/src/pill_probes/png_writer.rs",
    "cli/src/daily_driver/commands.rs", "cli/src/daily_driver/pill_config.rs", "voice_rs/tests/guardrails.rs",
    "tests/ui/native/pill-probe.mjs", "tests/ui/native/cards/pill-native-card.test.mjs", "tests/ui/native/cards/pill-native-corner-menu.test.mjs",
    "tests/ui/native/flow/pill-native-thread.test.mjs", "tests/ui/pill-web-look/test-pill-states.mjs",
];

/// AC-026 of `thread-corner-column`.
#[test]
fn the_corner_column_keeps_every_size_folder_dash_and_protected_path_rule() {
    let root = repo_root();
    // Cargo.lock gains no package and nothing under src/blocker-extension differs from main.
    assert_protected_paths_and_lock_unchanged(&root);
    let lock = git(&root, &["diff", "main", "--", "Cargo.lock"]);
    assert!(!lock.lines().any(|l| l.starts_with("+name = ")), "Cargo.lock gained a package: {lock}");
    // The other protected files are the same as in the main version, and none was added beside them.
    let protected = [
        "ui/Cargo.toml", "ui/src/native/card_flow.rs", "src/blocker-extension", "src/page-regions/regions.mjs", "daemon/src/page_facts.rs",
        "glide/src/msi", "glide/src/prompt.rs", "glide/src/types.rs", "glide/src/tokenizer.rs", "glide/src/model_store.rs",
        "glide/src/pass_k/prompts.rs", "glide/src/pass_k/stages.rs", "glide/src/bin/glide_cpu_bench/manifest.rs",
    ];
    let changed = git(&root, &[&["diff", "--name-only", "main", "--"][..], &protected[..]].concat());
    let added = git(&root, &[&["ls-files", "--others", "--exclude-standard", "--"][..], &protected[..]].concat());
    assert!(changed.trim().is_empty() && added.trim().is_empty(), "protected paths touched: {changed} {added}");
    for file in ["ui/Cargo.toml", "ui/src/native/card_flow.rs"] {
        assert_eq!(fs::read_to_string(root.join(file)).unwrap(), git(&root, &["show", &format!("main:{file}")]), "{file} differs from main");
    }

    // The list above is the whole feature: every pill or settings code file that differs from
    // main, or is new, is on it. So a file cannot be changed and skip the checks below.
    let code = |path: &Path| path.is_file() && matches!(path.extension().and_then(|e| e.to_str()), Some("rs" | "mjs" | "js" | "py"));
    let scope = ["ui/src", "cli/src"];
    let differs = git(&root, &[&["diff", "--name-only", "main", "--"][..], &scope[..]].concat());
    let fresh = git(&root, &[&["ls-files", "--others", "--exclude-standard", "--"][..], &scope[..]].concat());
    // Three files differ from main only through the usage card work this branch stands on.
    let earlier = ["ui/src/native/inline_rules/mod.rs", "ui/src/native/inline_rules/usage_card/mod.rs", "ui/src/native/inline_rules/usage_card/usage_fixtures.rs"];
    for file in differs.lines().chain(fresh.lines()).filter(|f| code(&root.join(f))) {
        assert!(CORNER_COLUMN_FILES.contains(&file) || CARD_FIXES_FILES.contains(&file) || TIMES_AND_LISTS_FILES.contains(&file) || MODEL_PAGES_FILES.contains(&file) || RULE_DESCRIPTIONS_FILES.contains(&file) || earlier.contains(&file), "{file} is changed but not on the corner column list");
    }

    // At most 349 lines a file, no long dash, and at most 8 code files in every folder touched.
    let mut folders: Vec<PathBuf> = Vec::new();
    for file in CORNER_COLUMN_FILES {
        let path = root.join(file);
        // The PNG writer moves into its own file only once its contract is open.
        if file.ends_with("png_writer.rs") && !path.exists() { continue; }
        let text = fs::read_to_string(&path).unwrap_or_else(|_| panic!("{file} is missing"));
        assert!(text.lines().count() <= 349, "{file} has {} lines", text.lines().count());
        assert!(!text.contains('\u{2014}') && !text.contains('\u{2013}'), "{file} has an em or en dash");
        let folder = path.parent().unwrap().to_path_buf();
        if !folders.contains(&folder) { folders.push(folder); }
    }
    assert!(folders.len() >= 20, "only {} folders were scanned", folders.len());
    for folder in &folders {
        let count = fs::read_dir(folder).unwrap().flatten().filter(|e| code(&e.path())).count();
        assert!(count <= 8, "{} holds {count} code files (more than 8)", folder.display());
    }
    println!("the_corner_column_keeps_every_size_folder_dash_and_protected_path_rule: {} files, {} folders ok", CORNER_COLUMN_FILES.len(), folders.len());
}
