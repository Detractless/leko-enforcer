//! full-app-discovery: the app catalog scans, dedupes, names, caches and matches apps.

mod background_filter;
mod fixtures;
mod save_race;

use std::path::PathBuf;
use std::sync::atomic::Ordering;

use leko_voice::app_catalog::name_match::{answer_query, find, in_sentence, Found};
use leko_voice::app_catalog::scan_cache::{self, CacheFile, Loaded, FILE_NAME, VERSION};
use fixtures::{apps_named, bundle, catalog, names, raw_bundle, root};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

/// AC-001: "the scan finds apps in subfolders and system folders and never looks inside a bundle"
#[test]
fn the_scan_finds_apps_in_subfolders_and_system_folders_and_never_looks_inside_a_bundle() {
    let dir = tempfile::tempdir().unwrap();
    let apps = dir.path().join("Applications");
    let vendor = apps.join("Vendor/Deep/Deeper");
    let home = dir.path().join("home/Applications");
    let system = dir.path().join("System/Applications");
    let utilities = system.join("Utilities");
    for folder in [&vendor, &home, &utilities] {
        std::fs::create_dir_all(folder).unwrap();
    }
    bundle(&apps, "Alpha", "t.alpha", None);
    bundle(&vendor, "Bravo", "t.bravo", None);
    bundle(&home, "Charlie", "t.charlie", None);
    bundle(&system, "Delta", "t.delta", None);
    bundle(&utilities, "Echo", "t.echo", None);
    let outside = bundle(&dir.path().join("elsewhere"), "Foxtrot", "t.foxtrot", None);
    // A helper app inside a bundle is not an app of its own.
    bundle(&apps.join("Alpha.app/Contents/Helpers"), "Alpha Helper", "t.helper", None);
    let roots = vec![root(&apps, 3), root(&home, 3), root(&system, 0), root(&utilities, 0)];
    let found = catalog(roots, vec![outside], None);
    found.refresh();
    assert_eq!(names(&found.apps()), ["Alpha", "Bravo", "Charlie", "Delta", "Echo", "Foxtrot"]);
    println!("the scan finds apps in subfolders and system folders and never looks inside a bundle: ok");
}

/// AC-002: "one bundle id is listed once and same named apps say their folder"
#[test]
fn one_bundle_id_is_listed_once_and_same_named_apps_say_their_folder() {
    let dir = tempfile::tempdir().unwrap();
    let (apps, utilities) = (dir.path().join("Applications"), dir.path().join("Applications/Utilities"));
    std::fs::create_dir_all(&utilities).unwrap();
    bundle(&apps, "Twice", "t.twice", None);
    bundle(&utilities, "Twice Link", "t.twice", None);
    bundle(&apps, "TextEdit", "t.edit.one", None);
    bundle(&utilities, "TextEdit", "t.edit.two", None);
    let found = catalog(vec![root(&apps, 3)], vec![], None);
    found.refresh();
    assert_eq!(names(&found.apps()), ["TextEdit in Applications", "TextEdit in Utilities", "Twice"]);
    println!("one bundle id is listed once and same named apps say their folder: ok");
}

/// AC-003: "an app with a broken info file is listed by its file name"
#[test]
fn an_app_with_a_broken_info_file_is_listed_by_its_file_name() {
    let dir = tempfile::tempdir().unwrap();
    let apps = dir.path().join("Applications");
    std::fs::create_dir_all(&apps).unwrap();
    bundle(&apps, "Plain", "t.plain", Some("Shown Name"));
    raw_bundle(&apps, "Broken", Some("<plist><dict><key>CFBundleName"));
    raw_bundle(&apps, "Missing", None);
    raw_bundle(&apps, "Empty", Some(""));
    let found = catalog(vec![root(&apps, 1)], vec![], None);
    found.refresh();
    assert_eq!(names(&found.apps()), ["Broken", "Empty", "Missing", "Shown Name"]);
    println!("an app with a broken info file is listed by its file name: ok");
}

/// AC-004: "the app cache is written to a temp file and renamed"
#[test]
fn the_app_cache_is_written_to_a_temp_file_and_renamed() {
    let dir = tempfile::tempdir().unwrap();
    let apps = dir.path().join("Applications");
    std::fs::create_dir_all(&apps).unwrap();
    bundle(&apps, "Alpha", "t.alpha", None);
    let path = dir.path().join("support").join(FILE_NAME);
    let found = catalog(vec![root(&apps, 1)], vec![], Some(path.clone()));
    found.refresh();
    assert!(matches!(scan_cache::load(&path), Loaded::Current(c) if c.apps.len() == 1));
    let left: Vec<_> = std::fs::read_dir(path.parent().unwrap()).unwrap().flatten().map(|e| e.file_name()).collect();
    assert_eq!(left, [std::ffi::OsString::from(FILE_NAME)], "no temp file is left behind");
    // A save that cannot finish leaves the old file whole: the target is a folder, so the rename fails.
    let blocked = dir.path().join("blocked.json");
    std::fs::create_dir_all(blocked.join("inner")).unwrap();
    let file = CacheFile { version: VERSION, apps: vec![], folders: vec![] };
    assert!(scan_cache::save(&blocked, &file).is_err());
    assert!(!blocked.with_extension("json.tmp").exists(), "the temp file is removed after a failure");
    let source = std::fs::read_to_string(repo().join("voice_rs/src/app_catalog/scan_cache.rs")).unwrap();
    assert!(source.contains("rename(&temp, path)"), "the save renames a temp file into place");
    println!("the app cache is written to a temp file and renamed: ok");
}

/// AC-005: "a broken app cache is reported and a failed scan never replaces a good one"
#[test]
fn a_broken_app_cache_is_reported_and_a_failed_scan_never_replaces_a_good_one() {
    let dir = tempfile::tempdir().unwrap();
    let apps = dir.path().join("Applications");
    std::fs::create_dir_all(&apps).unwrap();
    bundle(&apps, "Alpha", "t.alpha", None);
    let path = dir.path().join(FILE_NAME);
    assert_eq!(scan_cache::load(&path), Loaded::Missing, "no file is a first scan");
    for bad in ["", "   \n", "{not json"] {
        std::fs::write(&path, bad).unwrap();
        assert_eq!(scan_cache::load(&path), Loaded::Broken, "{bad:?}");
    }
    let found = catalog(vec![root(&apps, 1)], vec![], Some(path.clone()));
    found.start_now();
    assert_eq!(names(&found.apps()), ["Alpha"], "a full scan took the broken cache's place");
    assert!(matches!(scan_cache::load(&path), Loaded::Current(_)));

    // The folder turns unreadable: the scan fails and keeps both the list and the file.
    use std::os::unix::fs::PermissionsExt;
    let before = std::fs::read(&path).unwrap();
    std::fs::set_permissions(&apps, std::fs::Permissions::from_mode(0o000)).unwrap();
    found.refresh();
    std::fs::set_permissions(&apps, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(names(&found.apps()), ["Alpha"], "the good list stays");
    assert_eq!(std::fs::read(&path).unwrap(), before, "the good cache stays");
    println!("a broken app cache is reported and a failed scan never replaces a good one: ok");
}

/// AC-006: "an older app cache loads and is rebuilt"
#[test]
fn an_older_app_cache_loads_and_is_rebuilt() {
    let dir = tempfile::tempdir().unwrap();
    let apps = dir.path().join("Applications");
    std::fs::create_dir_all(&apps).unwrap();
    bundle(&apps, "Fresh", "t.fresh", None);
    let path = dir.path().join(FILE_NAME);
    for old in [r#"{"apps":[]}"#, r#"{"version":0,"apps":[{"name":"Stale","path":"/nowhere/Stale.app"}]}"#] {
        std::fs::write(&path, old).unwrap();
        assert!(matches!(scan_cache::load(&path), Loaded::Old(_)), "{old}");
    }
    let found = catalog(vec![root(&apps, 1)], vec![], Some(path.clone()));
    found.start_now();
    assert_eq!(names(&found.apps()), ["Fresh"]);
    assert!(matches!(scan_cache::load(&path), Loaded::Current(c) if c.version == VERSION));
    println!("an older app cache loads and is rebuilt: ok");
}

/// AC-007: "a turn reads no folder and a new app shows up without a restart"
#[test]
fn a_turn_reads_no_folder_and_a_new_app_shows_up_without_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let apps = dir.path().join("Applications");
    std::fs::create_dir_all(&apps).unwrap();
    bundle(&apps, "Alpha", "t.alpha", None);
    let found = catalog(vec![root(&apps, 1)], vec![], None);
    found.refresh();
    let reads = found.folder_reads();
    for _ in 0..5 {
        assert_eq!(names(&found.apps()), ["Alpha"]);
        assert!(found.rescan_if_changed().is_none(), "nothing changed, so nothing is scanned");
    }
    assert_eq!(found.folder_reads(), reads, "a turn with no change reads 0 folders");

    // A new app lands: the next turn only stats, a background rescan finds it.
    std::thread::sleep(std::time::Duration::from_millis(20));
    bundle(&apps, "Bravo", "t.bravo", None);
    assert_eq!(found.folder_reads(), reads);
    let handle = found.rescan_if_changed().expect("a change starts a rescan");
    handle.join().unwrap();
    assert_eq!(names(&found.apps()), ["Alpha", "Bravo"]);
    assert!(found.folder_reads() > reads);
    let _ = Ordering::SeqCst;
    println!("a turn reads no folder and a new app shows up without a restart: ok");
}

/// AC-008: "a close spelling or an alias finds the app and a far one does not"
#[test]
fn a_close_spelling_or_an_alias_finds_the_app_and_a_far_one_does_not() {
    let apps = apps_named(&["Spotify", "Stocks", "Slack", "WhatsApp", "Visual Studio Code", "Notes"]);
    let one = |query: &str| match find(query, &apps) {
        Found::One(app) => Some(app.name.clone()),
        _ => None,
    };
    assert_eq!(one("spotifi").as_deref(), Some("Spotify"));
    assert_eq!(one("what's app").as_deref(), Some("WhatsApp"));
    assert_eq!(one("vs code").as_deref(), Some("Visual Studio Code"));
    assert_eq!(one("slack").as_deref(), Some("Slack"), "an exact name beats Stocks");
    assert_eq!(one("slac").as_deref(), Some("Slack"));
    assert!(matches!(find("flibbertigibbet", &apps), Found::Nothing));
    assert!(matches!(find("sock", &apps), Found::Nothing) || one("sock").as_deref() != Some("Slack"));
    assert!(matches!(find("zzz", &apps), Found::Nothing));
    // A running app wins a near tie.
    let mut two = apps_named(&["Adobe Acrobat", "Adobe Photoshop"]);
    assert!(matches!(find("adobe", &two), Found::Which(tied) if tied.len() == 2));
    two[1].running = true;
    assert!(matches!(find("adobe", &two), Found::One(app) if app.name == "Adobe Photoshop"));
    println!("a close spelling or an alias finds the app and a far one does not: ok");
}

/// AC-010: "everyday words only match an app with the word app or inside the app question"
#[test]
fn everyday_words_only_match_an_app_with_the_word_app_or_inside_the_app_question() {
    let apps = apps_named(&["Home", "Clock", "News", "Notes", "Slack"]);
    let hits = |text: &str| names(&in_sentence(text, &apps));
    for sentence in ["block YouTube at home", "what time is it", "block news sites", "take notes on this"] {
        assert!(hits(sentence).is_empty(), "{sentence}: {:?}", hits(sentence));
    }
    assert_eq!(hits("block the Notes app"), ["Notes"]);
    assert_eq!(hits("block Slack"), ["Slack"], "a plain name still counts");
    // As the answer to the app question or typed in the footer, the word alone picks the app.
    assert!(matches!(find(&answer_query("notes"), &apps), Found::One(app) if app.name == "Notes"));
    assert!(matches!(find(&answer_query("Notes"), &apps), Found::One(app) if app.name == "Notes"));
    let source = std::fs::read_to_string(repo().join("voice_rs/dialogue/app-aliases.toml")).unwrap();
    assert!(source.contains("\"notes\"") && source.contains("\"home\""), "the cue words live in the toml file");
    println!("everyday words only match an app with the word app or inside the app question: ok");
}

/// model-fills-open-rule AC-002: "a one word app name said as two words is found in a sentence"
#[test]
fn a_one_word_app_name_said_as_two_words_is_found_in_a_sentence() {
    let apps = apps_named(&["Sketchpad", "Onit", "Maps", "Slack"]);
    let hits = |text: &str| names(&in_sentence(text, &apps));
    for sentence in ["sketch pad", "use my sketch pad application", "okay so I just want sketch pad for this one, all the time"] {
        assert_eq!(hits(sentence), ["Sketchpad"], "{sentence}");
    }
    assert_eq!(hits("stop sketch pad and Slack"), ["Sketchpad", "Slack"]);
    // A name shorter than five letters is never put together from two words.
    for sentence in ["turn on it for an hour", "look at the ma ps", "sketch the pad", "a pad to sketch on"] {
        assert!(hits(sentence).is_empty(), "{sentence}: {:?}", hits(sentence));
    }
    println!("a one word app name said as two words is found in a sentence: ok");
}

/// AC-016: "no apps a scan still running and an unreadable folder each give a usable list"
#[test]
fn no_apps_a_scan_still_running_and_an_unreadable_folder_each_give_a_usable_list() {
    let dir = tempfile::tempdir().unwrap();
    // No apps at all: an empty, usable list.
    let none = catalog(vec![root(&dir.path().join("Missing"), 3)], vec![], None);
    none.refresh();
    assert!(none.apps().is_empty());

    // A scan that has not finished: the running apps are listed without walking any folder.
    let apps = dir.path().join("Applications");
    std::fs::create_dir_all(&apps).unwrap();
    bundle(&apps, "Alpha", "t.alpha", None);
    let live = bundle(&apps, "Live", "t.live", None);
    let early = catalog(vec![root(&apps, 1)], vec![live], None);
    early.seed_from_running();
    assert_eq!(names(&early.apps()), ["Live"]);
    assert_eq!(early.folder_reads(), 0, "the seed read no folder");

    // One unreadable folder is skipped and the others are still listed.
    use std::os::unix::fs::PermissionsExt;
    let locked = dir.path().join("Locked");
    std::fs::create_dir_all(&locked).unwrap();
    bundle(&locked, "Hidden", "t.hidden", None);
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    let mixed = catalog(vec![root(&locked, 1), root(&apps, 1)], vec![], None);
    mixed.refresh();
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(names(&mixed.apps()), ["Alpha", "Live"]);
    println!("no apps a scan still running and an unreadable folder each give a usable list: ok");
}

/// AC-017: "no fuzzy match or folder walk crate was added"
#[test]
fn no_fuzzy_match_or_folder_walk_crate_was_added() {
    let manifest = std::fs::read_to_string(repo().join("voice_rs/Cargo.toml")).unwrap();
    // strsim and walkdir may already sit in the lock as other crates' needs; the lock must not change.
    let lock_changed = std::process::Command::new("git").args(["status", "--porcelain", "--", "Cargo.lock"]).current_dir(repo()).output().unwrap();
    assert!(lock_changed.stdout.is_empty(), "Cargo.lock changed");
    for banned in ["strsim", "walkdir", "fuzzy", "levenshtein", "jwalk", "ignore", "textdistance", "edit-distance", "triple_accel"] {
        assert!(!manifest.contains(banned), "voice_rs/Cargo.toml names {banned}");
    }
    println!("no fuzzy match or folder walk crate was added: ok");
}

/// AC-018: "the app catalog keeps layout caps and leaves protected files unchanged"
#[test]
fn the_app_catalog_keeps_layout_caps_and_leaves_protected_files_unchanged() {
    let folder = repo().join("voice_rs/src/app_catalog");
    let files: Vec<_> = std::fs::read_dir(&folder).unwrap().flatten().map(|e| e.path()).collect();
    assert!(files.len() <= 9, "{} files in app_catalog (mod.rs is not counted)", files.len());
    for file in files {
        let lines = std::fs::read_to_string(&file).unwrap().lines().count();
        assert!(lines <= 349, "{} has {lines} lines", file.display());
    }
    let main = std::fs::read_to_string(repo().join("voice_rs/src/main.rs")).unwrap();
    assert_eq!(main.lines().count(), 336, "voice_rs/src/main.rs gains no logic");
    let git = |args: &[&str]| {
        let out = std::process::Command::new("git").args(args).current_dir(repo()).output().unwrap();
        String::from_utf8_lossy(&out.stdout).to_string()
    };
    for path in ["src/blocker-extension", "glide/src/msi", "glide/src/pass_k/stages.rs", "Cargo.lock", "voice_rs/Cargo.toml"] {
        let changed = git(&["status", "--porcelain", "--", path]);
        assert!(changed.trim().is_empty(), "{path} changed: {changed}");
    }
    let structure = std::process::Command::new("python3").arg("tools/contract-runtime/check_structure.py").current_dir(repo()).output().unwrap();
    assert!(structure.status.success(), "{}", String::from_utf8_lossy(&structure.stdout));
    println!("the app catalog keeps layout caps and leaves protected files unchanged: ok");
}
