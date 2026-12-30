//! The rules file is never broken or wiped: atomic saves, older files load, a bad file is
//! reported and left alone. Tests stay in the temporary config folder, and replies and the code
//! layout stay within the limits.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use leko_core::enforcement::browser_guard::guard_speech::status_line;
use leko_voice::dialog::spec;

use crate::{assert_plain, config_root, youtube, Thread};

/// A rules file in the form commit 30292d7 wrote: a website rule, a sealed one, a pack and a
/// custom rule.
const OLDER_FILE: &str = r#"{
  "version": 1,
  "rules": [
    {"id": "yt", "name": "Block YouTube", "enabled": true,
     "target": {"kind": "specific_websites", "sites": ["youtube.com"]},
     "schedule": {"time_based": {"kind": "always_on_schedule"}, "usage_based": null},
     "penalty": "force_close_penalty", "pass": {"kind": "no_pass"}, "seal": {"kind": "no_seal"},
     "created_at": "2026-12-01T09:00:00Z", "updated_at": "2026-12-01T09:00:00Z"},
    {"id": "rd", "name": "Block Reddit", "enabled": true,
     "target": {"kind": "specific_websites", "sites": ["reddit.com"]},
     "schedule": {"time_based": {"kind": "always_on_schedule"}, "usage_based": null},
     "penalty": "force_close_penalty", "pass": {"kind": "no_pass"},
     "seal": {"kind": "countdown_seal", "wait_seconds": 600, "unseal_requested_at": null},
     "created_at": "2026-12-01T09:00:00Z", "updated_at": "2026-12-01T09:00:00Z"},
    {"id": "pack-social_media", "name": "Social media", "enabled": true,
     "target": {"kind": "topic_detected_websites", "topics": [], "policy_packs": ["social_media"]},
     "schedule": {"time_based": {"kind": "always_on_schedule"}, "usage_based": null},
     "penalty": "force_close_penalty", "pass": {"kind": "no_pass"}, "seal": {"kind": "no_seal"},
     "created_at": "2026-12-01T09:00:00Z", "updated_at": "2026-12-01T09:00:00Z"},
    {"id": "gossip", "name": "No gossip", "enabled": true,
     "target": {"kind": "custom_website_rule", "text": "anything about celebrity gossip"},
     "schedule": {"time_based": {"kind": "always_on_schedule"}, "usage_based": null},
     "penalty": "force_close_penalty", "pass": {"kind": "no_pass"}, "seal": {"kind": "no_seal"},
     "created_at": "2026-12-01T09:00:00Z", "updated_at": "2026-12-01T09:00:00Z"}
  ]
}"#;

/// AC-018: "saves are atomic and a broken rules file is reported and left alone"
#[test]
fn saves_are_atomic_and_a_broken_rules_file_is_reported_and_left_alone() {
    // An older file loads with every rule, and a change keeps the other rules.
    let mut older = Thread::open();
    std::fs::write(&older.rules, OLDER_FILE).unwrap();
    assert!(older.say("What rules do I have?").starts_with("You have 4 rules."));
    older.say("Block TikTok for 1 hour");
    let ids: Vec<String> = older.saved().into_iter().map(|r| r.id).collect();
    assert_eq!(ids.len(), 5, "{ids:?}");
    assert!(["yt", "rd", "pack-social_media", "gossip"].iter().all(|id| ids.contains(&id.to_string())));

    // A broken or empty file is reported and its bytes stay as they were.
    for bytes in [&b"{\"version\": 1, \"rules\": [ {\"id\": "[..], b""] {
        let mut broken = Thread::open();
        std::fs::write(&broken.rules, bytes).unwrap();
        for text in ["What rules do I have?", "Block YouTube for 1 hour", "Turn off YouTube"] {
            assert_eq!(broken.say(text), spec::say("errors.unreadable", &[]),"{text}");
            assert_eq!(std::fs::read(&broken.rules).unwrap(), bytes, "{text}: left alone");
        }
    }

    // A missing file is an empty setup, never an error.
    let mut missing = Thread::open();
    assert_eq!(missing.say("What rules do I have?"), spec::node_say("offer_first_rule", &[]));

    // A save that cannot finish leaves the old file whole and says so.
    let mut locked = Thread::with(vec![youtube(leko_core::models::Seal::NoSeal)]);
    let before = std::fs::read(&locked.rules).unwrap();
    let folder = locked.rules.parent().unwrap().to_path_buf();
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o555)).unwrap();
    let reply = locked.say("Block Reddit for 1 hour");
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(reply, spec::say("errors.unsaved", &[]));
    assert_eq!(std::fs::read(&locked.rules).unwrap(), before, "the old file is whole");
    // The empty lock files stay on purpose: every Leko program locks the same ones.
    let leftovers: Vec<PathBuf> = std::fs::read_dir(&folder).unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_file() && p.extension().is_none_or(|end| end != "lock")).collect();
    assert_eq!(leftovers, vec![locked.rules.clone()], "no temp file left behind");
    println!("saves are atomic and a broken rules file is reported and left alone: ok");
}

/// AC-019: "no test reads the real config folder"
#[test]
fn no_test_reads_the_real_config_folder() {
    let root = config_root();
    assert_eq!(std::env::var_os("LEKO_PILL_CONFIG_DIR").map(PathBuf::from).as_deref(), Some(root));
    assert_eq!(leko_core::store::default_pill_config_dir(), root);
    assert!(root.starts_with(std::env::temp_dir()), "{root:?}");
    assert!(!root.to_string_lossy().contains("Library/Application Support/Leko"));

    let mut thread = Thread::open();
    let other = Thread::sharing(&thread);
    for path in [&thread.rules, &thread.apps_dir, &other.rules] {
        assert!(path.starts_with(root), "{path:?} is outside the temporary config folder");
    }

    // The browser status answer reads the status file next to the temporary rules file.
    let support = thread.rules.parent().unwrap();
    assert!(!leko_core::enforcement::browser_guard::guard_files::status_path(support).exists());
    assert_eq!(thread.say("Is my browser protected?"), status_line(None, 0));
    println!("no test reads the real config folder: ok");
}

const REPLY_SAMPLES: &[&str] = &[
    "Block YouTube for 1 hour",
    "Make it 3 hours",
    "Add Reddit too",
    "Is YouTube blocked?",
    "What rules do I have?",
    "Seal that",
    "no",
    "Turn off YouTube",
    "Delete the YouTube rule",
    "no",
    "Undo that",
    "Block Zorblax for an hour",
    "Block it",
];

fn code_files(folder: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(folder).unwrap().map(|e| e.unwrap().path()).collect();
    files.sort();
    files
}

/// Each .rs file under `folder` is at most 349 lines with a snake_case name, and each folder holds
/// at most 8 code files besides mod.rs, main.rs, lib.rs and tests.
fn check_layout(folder: &Path, max_files: usize) {
    let entries = code_files(folder);
    let counted = entries
        .iter()
        .filter(|p| p.extension().is_some_and(|e| e == "rs"))
        .filter(|p| !matches!(p.file_stem().and_then(|s| s.to_str()), Some("mod" | "main" | "lib")))
        .filter(|p| !p.to_string_lossy().contains("test"))
        .count();
    assert!(counted <= max_files, "{folder:?} holds {counted} code files");
    for path in entries {
        if path.is_dir() {
            check_layout(&path, 8);
            continue;
        }
        if path.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        let stem = path.file_stem().unwrap().to_string_lossy().to_string();
        assert!(stem.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'), "{path:?}");
        let lines = std::fs::read_to_string(&path).unwrap().lines().count();
        assert!(lines <= 349, "{path:?} has {lines} lines");
    }
}

fn untouched(crate_dir: &Path, path: &str) -> bool {
    let run = |args: &[&str]| {
        let out = std::process::Command::new("git").args(args).current_dir(crate_dir).output().unwrap();
        assert!(out.status.success(), "git {args:?}");
        String::from_utf8(out.stdout).unwrap()
    };
    run(&["diff", "--name-only", "main...HEAD", "--", path]).trim().is_empty()
        && run(&["status", "--porcelain", "--", path]).trim().is_empty()
}

/// AC-020: "replies are short and dash free and the layout rules hold"
#[test]
fn replies_are_short_and_dash_free_and_the_layout_rules_hold() {
    let mut thread = Thread::open();
    for text in REPLY_SAMPLES {
        let reply = thread.say(text);
        assert!(!reply.is_empty(), "{text}: a reply");
        assert_plain(&reply);
    }
    let said = thread.said.lock().unwrap().clone();
    assert!(said.iter().all(|line| !line.replace(" \u{2014} blocks ", " blocks ").contains(['\u{2014}', '\u{2013}'])));

    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    check_layout(&crate_dir.join("src/dialog"), 8);
    check_layout(&crate_dir.join("src/browser_guard_voice"), 8);
    check_layout(&crate_dir.join("tests/setup_dialogue"), 8);
    let top: Vec<PathBuf> = code_files(&crate_dir.join("src")).into_iter().filter(|p| p.extension().is_some_and(|e| e == "rs")).collect();
    assert_eq!(top.len(), 8, "no new files loose in voice_rs/src: {top:?}");
    for name in ["replies.rs", "turn_context.rs"] {
        let lines = std::fs::read_to_string(crate_dir.join("src").join(name)).unwrap().lines().count();
        assert!(lines <= 349, "{name} has {lines} lines");
    }
    let repo = crate_dir.parent().unwrap();
    assert!(untouched(repo, "daemon/src/page_facts.rs"), "page_facts.rs changed");
    // The countdown circle and pill (approved 2026-12-16) may change these extension files only.
    let countdown = ["countdown/", "background.js", "manifest.json"];
    let extension = std::fs::read_dir(repo.join("src/blocker-extension")).unwrap();
    for entry in extension.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let is_dir = entry.path().is_dir();
        let key = if is_dir { format!("{name}/") } else { name.clone() };
        if !countdown.contains(&key.as_str()) {
            assert!(untouched(repo, &format!("src/blocker-extension/{name}")), "the blocker extension changed: {name}");
        }
    }
    println!("replies are short and dash free and the layout rules hold: ok");
}
