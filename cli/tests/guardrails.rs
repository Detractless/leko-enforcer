use sha2::{Digest, Sha256};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use leko_core::enforcement::{BrowserId, DefaultHandshake, ExtensionHandshake, GuardConfig};
use leko_core::models::specs::DeviceAction;
use leko_cli::arguments::parse;
use leko_cli::daily_driver::{binaries, launch_agents, Paths};
use leko_cli::services::enforcement_loop::enforce_with;
use leko_cli::services::os_executor::MockExecutor;

fn workspace() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap()
}

fn sources(directory: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().map(|value| value == "rs").unwrap_or(false) {
            found.push(path);
        }
    }
}

#[test]
fn the_cli_depends_only_on_the_native_core() {
    let manifest = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml")).unwrap();
    assert!(manifest.contains("leko-core"), "the native core is not a dependency");
    for banned in ["flate2", "crc32fast", "ctsettings", "zip_reader"] {
        assert!(!manifest.contains(banned), "legacy dep {} is listed", banned);
    }
    let mut files = Vec::new();
    sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut files);
    let mut hits = Vec::new();
    for file in files {
        let text = fs::read_to_string(&file).unwrap();
        let legacy = [["outside", "Hours"].concat(), ["every", "Open"].concat(), ["blocked", "_hours"].concat()];
        for banned in ["ctsettings", "zip_reader"].map(String::from).into_iter().chain(legacy) {
            if text.contains(&banned) {
                hits.push(format!("{}:{}", file.display(), banned));
            }
        }
    }
    assert!(hits.is_empty(), "legacy format code was reintroduced: {:?}", hits);
}

#[test]
fn the_full_workspace_builds_with_the_native_core() {
    let manifest = fs::read_to_string(workspace().join("Cargo.toml")).unwrap();
    for member in ["core", "cli", "enforcers/browser", "platform/macos", "platform/android"] {
        assert!(manifest.contains(member), "workspace member {} is missing", member);
    }
    let browser = BrowserId {
        pid: 1,
        bundle_id: "com.example.Browser".to_string(),
        profile: "Default".to_string(),
    };
    let heartbeats = std::collections::HashMap::new();
    let status = DefaultHandshake.status(&browser, &heartbeats, 10_000, 5_000);
    assert_eq!(format!("{:?}", status), "Missing");
    let _ = GuardConfig::default();
    assert_eq!(DeviceAction::Restart, DeviceAction::Restart);
}

const PROTECTED_DIGEST: &str = "d5a025db9b0347dfce3d14b2893ebc69833d31cebc61e9f87a47d80bf7a58409";

/// Sha256 over the names and bytes of the 28 protected files (repinned 2026-12-21: the upright LEKO timer notch).
fn protected_digest(root: &Path) -> String {
    let output = std::process::Command::new("git")
        .args([
            "ls-files", "src/blocker-extension", "src/page-regions",
            "enforcers",
        ])
        .current_dir(root)
        .output()
        .unwrap();
    assert!(output.status.success());
    let mut names: Vec<String> = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(str::to_string)
        .collect();
    names.sort();
    assert_eq!(names.len(), 28);
    let mut hasher = Sha256::new();
    for name in names {
        hasher.update(name.as_bytes());
        hasher.update([0]);
        hasher.update(fs::read(root.join(&name)).unwrap());
    }
    let digest = hasher.finalize();
    let mut text = String::with_capacity(64);
    for byte in digest {
        text.push_str(&format!("{:02x}", byte));
    }
    text
}

#[test]
fn shape_limits_protected_paths_and_fixed_flags_hold() {
    let root = workspace();
    let mut paths = Vec::new();
    for folder in ["core/src", "core/tests", "cli/src", "cli/tests"] {
        let mut found = Vec::new();
        sources(&root.join(folder), &mut found);
        paths.extend(found);
    }
    assert!(paths.len() >= 20, "the rewritten source tree lost its files");
    paths.push(root.join("docs/vocab/USER_VOCABULARY.md"));
    for full in paths {
        let text = fs::read_to_string(&full).unwrap();
        assert!(text.lines().count() < 350, "{} exceeds the line cap", full.display());
        assert!(!text.contains('\u{2014}'), "{} contains an em dash", full.display());
        let parent = full.parent().unwrap();
        // 8 code files a folder, as in check_structure.py (a sub-folder is no code file; test roots are exempt).
        let code_files = parent.read_dir().unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "rs")).count();
        assert!(["core/tests", "cli/tests"].iter().any(|name| parent == root.join(name)) || code_files <= 8, "{} has {code_files} code files", parent.display());
    }

    assert_eq!(protected_digest(root), PROTECTED_DIGEST);

    let raw: Vec<OsString> = vec![OsString::from("settings"), OsString::from("--json")];
    let mut out = Vec::new();
    let mut err = Vec::new();
    assert_eq!(leko_cli::run(&raw, &mut out, &mut err), 0);
    let settings: serde_json::Value = serde_json::from_slice(&out).unwrap();
    assert_eq!(settings["shadow_mode"], false);
    assert_eq!(settings["nsfw"], false);
    assert_eq!(settings["nsfw_overridable"], false);
}

#[test]
fn keepalive_compatible_loop_shuts_down_cleanly() {
    let dir = workspace().join("target").join(format!("leko-shutdown-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let store = dir.join("store.json");
    leko_core::store::save(&store, &leko_core::store::NativeStore {
        version: 1,
        rules: vec![],
    }).unwrap();
    let argv = ["enforce", store.to_str().unwrap(), "--at", "2026-01-01T12:00:00Z"]
        .iter().map(|value| value.to_string()).collect::<Vec<String>>();
    let parsed = parse(&argv).unwrap();
    let mut mock = MockExecutor::default();
    mock.shutdown = true;
    let mut out = Vec::new();
    let mut err = Vec::new();
    assert!(enforce_with(&parsed, &mut out, &mut err, &mut mock).is_ok());
    assert!(String::from_utf8(out).unwrap().contains("Enforcement ticks: 0"));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn agent_tests_never_touch_launch_agents_or_live_port() {
    println!("agent tests never touch launch agents or live port");
    let daily = workspace().join("cli/src/daily_driver");
    let module = fs::read_to_string(daily.join("mod.rs")).unwrap();
    for hook in ["LEKO_LAUNCH_AGENTS_DIR", "LEKO_BIN_DIR", "LEKO_DAEMON_PORT",
                 "LEKO_PILL_CONFIG_DIR"] {
        assert!(module.contains(hook), "missing test hook {}", hook);
    }
    let agents = fs::read_to_string(daily.join("launch_agents.rs")).unwrap();
    assert!(agents.contains("load_services") && agents.contains("ThrottleInterval"));
    let dispatch = fs::read_to_string(daily.join("commands.rs")).unwrap();
    let real_folder = format!("Library/{}{}", "Launch", "Agents");
    let loader = format!("launch{}", "ctl");
    let listener = format!("Tcp{}", "Listener");
    let env_set = format!("std::env::{}_var", "set");
    assert!(dispatch.contains("status") && !dispatch.contains(&loader));
    for name in ["arguments.rs", "guardrails.rs", "output_modes.rs"] {
        let text = fs::read_to_string(workspace().join("cli/tests").join(name)).unwrap();
        assert!(!text.contains(&real_folder), "{} names the real folder", name);
        assert!(!text.contains(&loader), "{} may load a service", name);
        assert!(!text.contains(&listener) && !text.contains(&env_set), "{} is unsafe", name);
    }
}

#[test]
fn daemon_plist_targets_native_leko_daemon_binary() {
    let root = std::env::temp_dir().join(format!("leko-cli-daemon-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let mut paths = Paths::for_test(&root);
    let release = paths.target_dir.join("release");
    fs::create_dir_all(&release).unwrap();
    for name in ["leko", "leko-pill", "leko-daemon", "glide-eval-cli", "leko-voice"] {
        fs::write(release.join(name), b"").unwrap();
    }
    let bin_plan = binaries::plan(&paths).expect("binary plan");
    assert_eq!(bin_plan.len(), 5);

    paths.load_services = false;
    let plans = launch_agents::plan(&paths);
    launch_agents::write_all(&paths, &plans).expect("write plists");
    let daemon_plist = fs::read_to_string(paths.plist_path("com.leko.daemon")).unwrap();
    assert!(daemon_plist.contains("leko-daemon"));
    assert!(!daemon_plist.contains("src.daemon.server"));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn pill_plist_targets_native_leko_voice_binary() {
    let root = std::env::temp_dir().join(format!("leko-cli-pill-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let mut paths = Paths::for_test(&root);
    paths.load_services = false;
    let plans = launch_agents::plan(&paths);
    launch_agents::write_all(&paths, &plans).expect("write plists");
    let pill_plist = fs::read_to_string(paths.plist_path("com.leko.pill")).unwrap();
    assert!(pill_plist.contains("leko-voice"));
    assert!(!pill_plist.contains("voice.session.runtime"));
    let _ = fs::remove_dir_all(&root);
}

/// `main` just before F5 (covers F5's files after it merges); protected paths use PROTECTED_BASE (2026-12-17).
const F5_BASE: &str = "2ebc835be1d272c99bb925ff7ee388efece4051f";
const PROTECTED_BASE: &str = "e3162b5"; // 2026-12-21: after the timer notch, Wi GPTQ and the CPU batch fix

fn git_lines(args: &[&str]) -> Vec<String> {
    let output = std::process::Command::new("git").args(args).current_dir(workspace()).output().unwrap();
    assert!(output.status.success(), "git {args:?} failed");
    String::from_utf8(output.stdout).unwrap().lines().map(str::to_string).collect()
}

fn is_code(name: &str) -> bool {
    [".rs", ".js", ".mjs"].iter().any(|ext| name.ends_with(ext))
}

#[test]
fn new_messages_have_no_long_dashes_and_protected_paths_hold() {
    let root = workspace();
    for protected in ["src/blocker-extension", "glide/src/msi"] {
        let changed = git_lines(&["diff", "--name-only", PROTECTED_BASE, "--", protected]);
        let added = git_lines(&["ls-files", "--others", "--exclude-standard", "--", protected]);
        assert!(changed.is_empty() && added.is_empty(), "{protected} changed: {changed:?} {added:?}");
    }
    let untracked = git_lines(&["ls-files", "--others", "--exclude-standard"]);
    let mut new_files = git_lines(&["diff", "--name-only", "--diff-filter=A", F5_BASE]);
    new_files.extend(untracked.iter().cloned());
    let mut touched = git_lines(&["diff", "--name-only", F5_BASE]);
    touched.extend(untracked.iter().cloned());
    let touched: Vec<String> = touched.into_iter().filter(|name| is_code(name) && root.join(name).is_file()).collect();
    assert!(touched.iter().any(|name| name.ends_with("site_routes/mod.rs")), "F5 files not found: {touched:?}");

    let long_dash = |line: &str| line.contains('\u{2014}') || line.contains('\u{2013}');
    for name in &touched {
        let text = fs::read_to_string(root.join(name)).unwrap();
        assert!(text.lines().count() <= 350, "{name} is over 350 lines");
        if new_files.contains(name) {
            assert!(!text.lines().any(long_dash), "{name} has a long dash");
        }
    }
    for line in git_lines(&["diff", "-U0", F5_BASE, "--", "core", "cli", "daemon", "voice_rs"]) {
        if line.starts_with('+') && !line.starts_with("+++") {
            assert!(!long_dash(&line), "a new line has a long dash: {line}");
        }
    }
    for name in new_files.iter().filter(|name| is_code(name) && !["cli/tests", "core/tests", "canvas/tests"].iter().any(|d| std::path::Path::new(name).parent() == Some(std::path::Path::new(d)))) {
        let folder = root.join(name).parent().unwrap().to_path_buf();
        let code = fs::read_dir(&folder)
            .unwrap()
            .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
            .filter(|file| is_code(file) && !file.contains("test") && !matches!(file.as_str(), "mod.rs" | "main.rs" | "lib.rs"))
            .count();
        assert!(code <= 8, "{} has {code} code files", folder.display());
    }
}

const F6_BASE: &str = "6ea36ea936085d54f657ded7935cdc9b04b563f2";

fn counts_as_code(name: &str) -> bool {
    let code = [".rs", ".js", ".mjs", ".py", ".html", ".css", ".swift"].iter().any(|ext| name.ends_with(ext));
    code && !name.contains("test") && !name.starts_with("index.")
}

#[test]
fn native_pill_keeps_protected_paths_and_layout_rules() {
    let root = workspace();
    for protected in ["src/blocker-extension", "glide/src/msi", "src/page-regions", "enforcers"] {
        let changed = git_lines(&["diff", "--name-only", PROTECTED_BASE, "--", protected]);
        let added = git_lines(&["ls-files", "--others", "--exclude-standard", "--", protected]);
        assert!(changed.is_empty() && added.is_empty(), "{protected} changed: {changed:?} {added:?}");
    }
    assert_eq!(protected_digest(root), PROTECTED_DIGEST);
    assert!(!root.join("ui/src/web").exists(), "the web pill files are gone");
    let manifest = fs::read_to_string(root.join("ui/Cargo.toml")).unwrap();
    assert!(!manifest.contains("wry") && !manifest.contains("tao"), "the pill links no WebView");

    for folder in ["ui/src", "ui/src/native", "ui/src/pill_probes", "ui/src/daily_driver", "tests/ui", "tests/ui/native"] {
        let names: Vec<String> = fs::read_dir(root.join(folder)).unwrap()
            .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
            .collect();
        let code = names.iter().filter(|name| counts_as_code(name)).count();
        assert!(code <= 8, "{folder} has {code} code files");
        for name in names.iter().filter(|name| is_code(name)) {
            let text = fs::read_to_string(root.join(folder).join(name)).unwrap();
            assert!(text.lines().count() <= 350, "{folder}/{name} is over 350 lines");
        }
    }

    let long_dash = |line: &str| line.contains('\u{2014}') || line.contains('\u{2013}');
    let areas = ["ui", "voice_rs", "tests/ui", "cli/tests"];
    let mut args = vec!["diff", "-U0", F6_BASE, "--"];
    args.extend(areas);
    for line in git_lines(&args) {
        if line.starts_with('+') && !line.starts_with("+++") {
            assert!(!long_dash(&line), "a new line has a long dash: {line}");
        }
    }
    let mut untracked_args = vec!["ls-files", "--others", "--exclude-standard", "--"];
    untracked_args.extend(areas);
    for name in git_lines(&untracked_args).into_iter().filter(|name| is_code(name)) {
        let text = fs::read_to_string(root.join(&name)).unwrap();
        assert!(!text.lines().any(long_dash), "{name} has a long dash");
        assert!(text.lines().count() <= 350, "{name} is over 350 lines");
    }
}

/// AC-019: "renames keep layout caps and leave protected files unchanged"
#[test]
fn renames_keep_layout_caps_and_leave_protected_files_unchanged() {
    const BASE: &str = "491b2be"; // touched-file checks; protected paths use PROTECTED_BASE
    let protected = ["src/blocker-extension", "src/page-regions/regions.mjs", "glide/src/msi", "glide/src/prompt.rs",
        "glide/src/types.rs", "glide/src/tokenizer.rs", "glide/src/model_store.rs", "glide/src/pass_k/prompts.rs",
        "glide/src/pass_k/stages.rs", "glide/src/glide_cpu_bench/manifest.rs", "glide/src/q8_gates/self_contained.rs",
        "ui/Cargo.toml", "daemon/src/page_facts.rs"];
    for path in protected {
        let changed = git_lines(&["diff", "--name-only", PROTECTED_BASE, "--", path]);
        let added = git_lines(&["ls-files", "--others", "--exclude-standard", "--", path]);
        assert!(changed.is_empty() && added.is_empty(), "{path} changed: {changed:?} {added:?}");
    }
    let mut touched = git_lines(&["diff", "--name-only", "--diff-filter=AM", BASE]);
    touched.extend(git_lines(&["ls-files", "--others", "--exclude-standard"]));
    let code = [".rs", ".mjs", ".js", ".swift", ".py"];
    for name in touched.iter().filter(|name| code.iter().any(|ext| name.ends_with(ext))) {
        let Ok(text) = fs::read_to_string(workspace().join(name)) else { continue };
        assert!(text.lines().count() <= 349, "{name} is over 349 lines");
        assert!(!text.contains('\u{2014}') && !text.contains('\u{2013}'), "{name} has a long dash");
    }
    let structure = std::process::Command::new("python3")
        .arg(workspace().join("tools/contract-runtime/check_structure.py"))
        .output()
        .unwrap();
    assert!(structure.status.success(), "{}", String::from_utf8_lossy(&structure.stdout));
    println!("renames keep layout caps and leave protected files unchanged: ok");
}
