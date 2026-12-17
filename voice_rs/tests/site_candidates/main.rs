//! The tab candidates of "Which website should I block?", their log reading and the layout rules.
//! Every test takes the serial lock first: the runtime folder and the words in use are shared.
#![allow(dead_code)]

mod flows;
mod site_list;
mod test_rig;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use leko_voice::conversation::footer_of;
use leko_voice::dialog::candidates::{history_tail, tab_pick, Candidates};
use serde_json::Value;
use test_rig::{at_site_question, in_front, row_line, serial, Runtime, Thread, CHROME};

fn labels(footer: &Value) -> Vec<String> {
    footer["options"].as_array().unwrap().iter().map(|o| o["label"].as_str().unwrap().to_string()).collect()
}

fn site_labels(thread: &Thread) -> Vec<String> {
    labels(&footer_of(&thread.ctx))
}

/// AC-001: "the active tab is the last checked page when a browser is in front"
#[test]
fn the_active_tab_is_the_last_checked_page_when_a_browser_is_in_front() {
    let _lock = serial();
    let _runtime = Runtime::with_pages(&["news.example.com", "reddit.com", "reddit.com", "youtube.com"]);
    let _front = in_front(Some(CHROME));
    let thread = at_site_question();
    let shown = site_labels(&thread);
    assert_eq!(shown[0], "Active tab: youtube.com", "{shown:?}");
    assert_eq!(shown[1], "Most-used tab: reddit.com", "{shown:?}");
    assert_eq!(&shown[2..], ["Type websites…", "Upload site list…"], "{shown:?}");
    let footer = footer_of(&thread.ctx);
    assert_eq!(footer["options"][0]["id"], "youtube.com", "the tab option carries the domain, not its label");

    // The last row is a page that is not a site (a new tab, a local page): no active tab.
    drop(thread);
    let _runtime = Runtime::with_rows(&[("https://reddit.com/r/all", "reddit.com"), ("chrome://newtab/", "newtab")]);
    let shown = site_labels(&at_site_question());
    assert!(shown.iter().all(|label| !label.starts_with("Active tab")), "{shown:?}");
    let _runtime = Runtime::with_rows(&[("https://reddit.com/", "reddit.com"), ("http://localhost:3000/", "localhost")]);
    let shown = site_labels(&at_site_question());
    assert!(shown.iter().all(|label| !label.starts_with("Active tab")), "{shown:?}");
    println!("the active tab is the last checked page when a browser is in front: ok");
}

fn rows_of(pages: &[&str]) -> Vec<history_tail::Row> {
    let text: String = pages.iter().map(|d| row_line(&format!("https://{d}/"), d)).collect();
    history_tail::rows(&text)
}

/// AC-002: "the most used tab is the busiest other site and ties go to the newest"
#[test]
fn the_most_used_tab_is_the_busiest_other_site_and_ties_go_to_the_newest() {
    let _lock = serial();
    let thread = Thread::with(vec![
        test_rig::scripted_thread::site_rule("r1", "Blocked", &["blocked.com"], true),
        test_rig::scripted_thread::site_rule("r2", "Off", &["off.com"], false),
    ]);
    let pick = |pages: &[&str]| tab_pick::choose(&rows_of(pages), &thread.rules);

    // Three each; b is newer than a, so b wins the tie. The active page is c.
    let found = pick(&["a.com", "a.com", "b.com", "a.com", "b.com", "b.com", "c.com"]);
    assert_eq!((found.active.as_deref(), found.most_used.as_deref()), (Some("c.com"), Some("b.com")));
    // The busiest site is the active one: the next busiest takes the option.
    let found = pick(&["a.com", "b.com", "b.com", "a.com", "a.com", "a.com"]);
    assert_eq!((found.active.as_deref(), found.most_used.as_deref()), (Some("a.com"), Some("b.com")));
    // Every recent row is the active domain: no most-used option.
    let found = pick(&["a.com", "a.com", "a.com"]);
    assert_eq!((found.active.as_deref(), found.most_used), (Some("a.com"), None));
    // A site an enabled rule already blocks is left out; one on a disabled rule is not.
    let found = pick(&["blocked.com", "blocked.com", "blocked.com", "x.com", "off.com", "off.com", "y.com"]);
    assert_eq!(found.most_used.as_deref(), Some("off.com"), "{found:?}");
    // Only the newest 200 rows count: old.com leads overall, yet loses inside the window.
    let mut long = vec!["old.com"; 120];
    long.extend(vec!["fresh.com"; 99]);
    long.extend(["mid.com", "last.com"]);
    let found = pick(&long);
    assert_eq!(found.most_used.as_deref(), Some("fresh.com"), "{found:?}");
    println!("the most used tab is the busiest other site and ties go to the newest: ok");
}

/// AC-003: "missing or broken history just leaves the tab options out"
#[test]
fn missing_or_broken_history_just_leaves_the_tab_options_out() {
    let _lock = serial();
    let plain = ["Type websites…", "Upload site list…"];
    let expect_plain = |why: &str| {
        let shown = site_labels(&at_site_question());
        assert_eq!(shown, plain, "{why}: {shown:?}");
    };
    {
        let _front = in_front(Some(CHROME));
        let runtime = Runtime::empty();
        expect_plain("no log file");
        std::fs::write(runtime.log(), "").unwrap();
        expect_plain("an empty log");
        std::fs::write(runtime.log(), "not json\n{\"url\":\n\u{0}\u{1}garbage\n[1,2]\n").unwrap();
        expect_plain("a broken log");
        std::fs::write(runtime.log(), [0xff_u8, 0xfe, b'\n', 0xc3]).unwrap();
        expect_plain("a log that is not text");
        std::fs::remove_file(runtime.log()).unwrap();
        std::fs::create_dir(runtime.log()).unwrap();
        expect_plain("a log that is a folder");
    }
    // A good log with no browser in front, or one that is not a known browser.
    let _runtime = Runtime::with_pages(&["reddit.com", "youtube.com"]);
    for front in [None, Some("com.example.TextEditor")] {
        let _front = in_front(front);
        expect_plain(&format!("front app {front:?}"));
    }
    // The thread still works: typing a site goes on to the schedule question.
    let _front = in_front(None);
    let mut thread = at_site_question();
    assert!(thread.say("reddit.com").starts_with("What schedule should I use for reddit.com"));
    println!("missing or broken history just leaves the tab options out: ok");
}

/// AC-004: "reading candidates touches only the log tail and is fast"
#[test]
fn reading_candidates_touches_only_the_log_tail_and_is_fast() {
    let _lock = serial();
    // A 40 MB log (a sparse hole, then real rows at the end): only the tail may be read.
    let runtime = Runtime::empty();
    let file = std::fs::File::create(runtime.log()).unwrap();
    file.set_len(40 * 1024 * 1024).unwrap();
    drop(file);
    let mut tail: String = (0..40).map(|_| row_line("https://old.example.com/", "old.example.com")).collect();
    tail.push_str(&row_line("https://youtube.com/watch", "youtube.com"));
    use std::io::{Seek, SeekFrom, Write};
    let mut file = std::fs::OpenOptions::new().write(true).open(runtime.log()).unwrap();
    file.seek(SeekFrom::End(0)).unwrap();
    file.write_all(tail.as_bytes()).unwrap();
    drop(file);
    let before = std::fs::read(runtime.log()).map(|bytes| (bytes.len(), bytes.iter().filter(|b| **b != 0).count())).unwrap();
    let (text, read) = history_tail::read_tail(&runtime.log()).expect("the tail reads");
    assert!(read <= history_tail::TAIL_BYTES, "read {read} bytes");
    assert!(text.trim_end().ends_with("\"blocked\":false}"), "the newest row is at the end");

    // A full 64 KB tail of real rows: choosing candidates is fast.
    let rows: String = (0..800).map(|n| row_line(&format!("https://site{}.com/", n % 7), &format!("site{}.com", n % 7))).collect();
    std::fs::write(runtime.log(), &rows).unwrap();
    let _front = in_front(Some(CHROME));
    let started = Instant::now();
    let found = Candidates::open(Path::new(""));
    let elapsed = started.elapsed();
    assert!(found.active.is_some() && found.most_used.is_some(), "{found:?}");
    assert!(elapsed.as_millis() < 100, "reading candidates took {elapsed:?}");

    // Nothing is written: the log is the same after reading as before.
    std::fs::write(runtime.log(), &tail).unwrap();
    let kept = std::fs::read(runtime.log()).unwrap();
    let _ = Candidates::open(Path::new(""));
    assert_eq!(std::fs::read(runtime.log()).unwrap(), kept, "the log was changed");
    assert!(before.1 > 0);

    // No HTTP client is added.
    let manifest = std::fs::read_to_string(repo_root().join("voice_rs/Cargo.toml")).unwrap();
    for client in ["reqwest", "ureq", "hyper", "isahc", "attohttpc", "curl", "surf", "minreq"] {
        assert!(!manifest.contains(client), "{client} is an HTTP client");
    }
    println!("reading candidates touches only the log tail and is fast: ok");
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

fn git(args: &[&str]) -> String {
    let out = Command::new("git").args(args).current_dir(repo_root()).output().expect("git runs");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn packages(lock: &str) -> usize {
    lock.matches("[[package]]").count()
}

/// The only daemon paths Wave 2A usage-day-store may add or change: the 7 approved source
/// entries and its own `daemon/tests/active_site/` evidence. `page_facts.rs` stays locked.
/// 2026-12-17 test repair: also the approved policy.rs and test changes since 9903fb9
/// (limit sharing, time left, usage clock) and the countdown pill in the extension.
const WAVE2A_DAEMON: [&str; 15] = [
    "daemon/tests/http_compat.rs",
    "daemon/tests/http_compat/",
    "daemon/src/policy.rs",
    "daemon/tests/policy_and_speech.rs",
    "daemon/tests/limit_sharing.rs",
    "daemon/tests/time_left.rs",
    "src/blocker-extension/",
    "daemon/src/site_routes/usage_site/",
    "daemon/src/live_cache/usage_log/",
    "daemon/src/evaluate.rs",
    "daemon/src/server.rs",
    "daemon/src/site_routes/mod.rs",
    "daemon/src/live_cache/mod.rs",
    "daemon/tests/active_site/",
    "daemon/tests/wave2/policy_packs.rs",
];

/// AC-013: "the layout rules hold and no daemon or extension file changes"
#[test]
fn the_layout_rules_hold_and_no_daemon_or_extension_file_changes() {
    let _lock = serial();
    let root = repo_root();
    let folder = root.join("voice_rs/src/dialog/candidates");
    let files: Vec<PathBuf> = std::fs::read_dir(&folder).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "rs")).collect();
    assert!(!files.is_empty() && files.len() <= 8, "{} code files", files.len());
    let sentence = regex::Regex::new(r#""[A-Z][^"{}]* [^"{}]* [^"{}]*[.?!]""#).unwrap();
    for file in &files {
        let text = std::fs::read_to_string(file).unwrap();
        let shown = file.file_name().unwrap().to_string_lossy().into_owned();
        assert!(text.lines().count() <= 349, "{shown} has {} lines", text.lines().count());
        let name = file.file_stem().unwrap().to_string_lossy().into_owned();
        assert!(name.chars().all(|c| c.is_ascii_lowercase() || c == '_'), "{shown} is not snake_case");
        for bad in ["utils", "helpers", "common", "manager", "misc"] {
            assert!(!name.contains(bad), "{shown} is named {bad}");
        }
        assert!(!text.contains('\u{2014}') && !text.contains('\u{2013}'), "{shown} holds a long dash");
        for line in text.lines().filter(|l| !l.trim_start().starts_with("//")) {
            assert!(!sentence.is_match(line), "{shown} holds a sentence that belongs in maeve.toml: {line}");
        }
    }
    // No daemon, extension, page-region or enforcer file changed since 9903fb9, the approved
    // vocabulary alignment (the last intended daemon change after the first contract, 46c48d7),
    // except the daemon files Wave 2A usage-day-store was approved to add or change (AC-007, AC-009).
    let wave2a = |p: &str| WAVE2A_DAEMON.iter().any(|ok| if ok.ends_with('/') { p.starts_with(ok) } else { p == *ok });
    for path in ["daemon", "src/blocker-extension", "src/page-regions/regions.mjs", "enforcers"] {
        let committed = git(&["diff", "--name-only", "9903fb9", "--", path]);
        let local = git(&["status", "--porcelain", "--untracked-files=all", "--", path]);
        let changed = committed.lines().chain(local.lines().map(|l| l.get(3..).unwrap_or(l))).map(str::trim);
        for file in changed.filter(|f| !f.is_empty()) {
            assert!(wave2a(file), "{path} changed: {file}");
        }
    }
    assert_eq!(packages(&std::fs::read_to_string(root.join("Cargo.lock")).unwrap()), packages(&git(&["show", "HEAD:Cargo.lock"])), "Cargo.lock gained a package");
    assert_eq!(std::fs::read_to_string(root.join("voice_rs/src/main.rs")).unwrap().lines().count(), 348);
    let crate_src = std::fs::read_dir(root.join("voice_rs/src")).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "rs")).count();
    assert_eq!(crate_src, 8, "voice_rs/src keeps exactly 8 files");
    println!("the layout rules hold and no daemon or extension file changes: ok");
}
