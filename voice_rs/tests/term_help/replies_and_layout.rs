//! The checks behind AC-001, AC-007, AC-017 and AC-019 (their tests are in main.rs): the one term
//! file, the help reply limits, the tooltip source and the layout and protected paths.

use std::path::{Path, PathBuf};

use leko_voice::dialog::actions::PendingQuestion;
use leko_voice::dialog::block_step::plain;
use leko_voice::dialog::term_help::terms;
use leko_voice::dialog::spec;
use serde_json::Value;

use crate::{assert_plain, gossip, reddit_pomodoro, sites, social_pack, youtube_hour, Thread};

/// "rule", then the 23 ladder terms: the five pillars, Whole Device, the two schedule kinds, the
/// twelve target and schedule kinds, and one value each for Penalty, Pass and Seal.
const IDS: [&str; 24] = [
    "rule", "target", "schedule", "penalty", "pass", "seal", "whole_device", "time_based", "usage_based", "specific_apps", "allow_only_apps",
    "specific_websites", "topic_detected_websites", "allow_only_websites", "custom_website_rule", "always_on_schedule", "one_time_schedule",
    "routine_schedule", "pomodoro_schedule", "time_limit", "session_limit", "force_close_penalty", "earn_pass", "countdown_seal",
];

fn crate_dir() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn repo() -> &'static Path {
    crate_dir().parent().unwrap()
}

fn term_file() -> PathBuf {
    repo().join("docs/vocab/leko-terms.json")
}

fn file_terms() -> Vec<Value> {
    let json: Value = serde_json::from_str(&std::fs::read_to_string(term_file()).unwrap()).unwrap();
    json["terms"].as_array().unwrap().clone()
}

fn text<'a>(term: &'a Value, key: &str) -> &'a str {
    term[key].as_str().unwrap_or_else(|| panic!("{key} missing in {term}"))
}

fn no_dash(line: &str) {
    assert!(!line.contains('\u{2014}') && !line.contains('\u{2013}'), "dash in: {line}");
}

/// The file the `include_str!` in `source` points at, resolved from that source file.
fn included(source: &str) -> PathBuf {
    let path = repo().join(source);
    let code = std::fs::read_to_string(&path).unwrap_or_else(|_| panic!("{source} is missing"));
    let start = code.find("include_str!(\"").unwrap_or_else(|| panic!("{source} reads no file at build time")) + 14;
    let rel = &code[start..start + code[start..].find('"').unwrap()];
    path.parent().unwrap().join(rel).canonicalize().unwrap()
}

/// AC-019: "one term file holds a short definition for every ladder term"
#[test]
fn one_term_file_holds_a_short_definition_for_every_ladder_term() {
    check_term_file();
    println!("one term file holds a short definition for every ladder term: ok");
}

pub fn check_term_file() {
    let list = file_terms();
    assert_eq!(list.iter().map(|t| text(t, "id")).collect::<Vec<_>>(), IDS, "exactly rule and the 23 ladder terms");
    let vocabulary = std::fs::read_to_string(repo().join("docs/vocab/USER_VOCABULARY.md")).unwrap();
    let ladder: Value = serde_json::from_str(&std::fs::read_to_string(repo().join("docs/vocab/leko-ladder.json")).unwrap()).unwrap();
    let rung_ids: Vec<&str> = ladder["rungs"].as_array().unwrap().iter().map(|r| r["id"].as_str().unwrap()).collect();
    for term in &list {
        // "rule" is the one term that is a plain word for the whole ladder, not a rung of it.
        assert!(text(term, "id") == "rule" || rung_ids.contains(&text(term, "id")), "{} is not a ladder rung", text(term, "id"));
        let forms: Vec<&str> = term["forms"].as_array().unwrap().iter().map(|f| f.as_str().unwrap()).collect();
        assert!(!forms.is_empty(), "{forms:?}");
        // Plain "apps" and "websites" stay plain words in a reply.
        assert!(!forms.iter().any(|f| ["apps", "websites", "app", "website"].contains(&f.to_lowercase().as_str())), "{forms:?}");
        let (spoken, tooltip) = (text(term, "spoken"), text(term, "tooltip"));
        assert!(spoken.chars().count() <= 160, "{spoken}");
        assert!(tooltip.chars().count() <= 110, "{tooltip}");
        [spoken, tooltip].map(no_dash);
        assert!(vocabulary.contains(text(term, "doc_anchor")), "{}: agrees with USER_VOCABULARY.md", text(term, "id"));
    }
    for near in ["lock", "timer", "block list", "focus mode"] {
        assert!(!list.iter().any(|t| text(t, "id") == near), "{near} crept in");
    }
    // Voice and the pill both build from this one file.
    let file = term_file().canonicalize().unwrap();
    assert_eq!(included("voice_rs/src/dialog/term_help/terms.rs"), file);
    assert_eq!(included("ui/src/native/term_hints/term_spans.rs"), file);
    assert_eq!(terms::all().len(), 24);
}

/// The terms a reply may use: its own term and the words its definition uses.
fn allowed(reply: &str) -> Vec<&'static str> {
    if reply == spec::say("terms.menu", &[]) ||reply.contains(" is not a Leko word.") {
        return IDS.to_vec();
    }
    if reply.starts_with("I can block a site") {
        return vec!["seal", "topic_detected_websites"];
    }
    match terms::all().iter().find(|t| reply.starts_with(&t.spoken)) {
        Some(term) => {
            let mut ids: Vec<&str> = terms::mentioned(&plain(&term.spoken)).iter().map(|t| t.id.as_str()).collect();
            ids.push(term.id.as_str());
            // The example names the user's real setup, so the words it uses are its own.
            ids.extend(terms::mentioned(&plain(&reply[term.spoken.len()..])).iter().map(|t| t.id.as_str()));
            ids
        }
        None => Vec::new(),
    }
}

pub fn check_help_replies() {
    let menu = spec::say("terms.menu", &[]);
    let mut replies = vec![menu.clone(), spec::say("general.capability", &[]), spec::node_say("focus_rule", &[("sites", "YouTube and Reddit")])];
    assert!(menu.contains(&terms::term_list()));
    let mut off = sites("rd", "Block Reddit", &["reddit.com"]);
    off.enabled = false;
    let setups = [vec![], vec![youtube_hour(), social_pack(), gossip(), reddit_pomodoro()], vec![off], vec![sites("yt", "Block YouTube", &["youtube.com"])]];
    for rules in setups {
        let mut thread = Thread::with(rules);
        let mut said: Vec<String> = terms::all().iter().map(|t| format!("What does {} mean?", t.forms.last().unwrap())).collect();
        said.extend(
            ["What can you do?", "What does flux mean?", "I really want to watch YouTube right now", "no", "Can you help me focus?", "no", "I keep getting distracted", "yes"]
                .map(str::to_string),
        );
        for line in said {
            // A yes or no counts only when it answers one of this contract's offers.
            let offer = matches!(thread.ctx.dialog.frame.pending_question, Some(PendingQuestion::FocusBlock { .. } | PendingQuestion::TurnOnFor { .. }));
            let reply = thread.say(&line);
            if offer || !matches!(line.as_str(), "yes" | "no") {
                replies.push(reply);
            }
        }
    }
    for reply in &replies {
        assert_plain(reply);
        let ok = allowed(reply);
        // "rule" is an everyday word in a reply, not a ladder term used outside its meaning.
        for term in terms::mentioned(&plain(reply)).into_iter().filter(|t| t.id != "rule") {
            assert!(ok.contains(&term.id.as_str()), "{} used outside its meaning in: {reply}", term.id);
        }
    }
}

pub fn check_tooltip_source() {
    let voice: Vec<(String, String, String)> = terms::all().iter().map(|t| (t.id.clone(), t.spoken.clone(), t.tooltip.clone())).collect();
    let file: Vec<(String, String, String)> =
        file_terms().iter().map(|t| (text(t, "id").into(), text(t, "spoken").into(), text(t, "tooltip").into())).collect();
    assert_eq!(voice, file, "voice reads the same file");
    assert_eq!(included("ui/src/native/term_hints/term_spans.rs"), term_file().canonicalize().unwrap(), "the pill reads it too");
    for term in terms::all() {
        let mut thread = Thread::with(vec![youtube_hour()]);
        let reply = thread.say(&format!("What does {} mean?", term.forms[0]));
        assert!(reply.starts_with(&term.spoken), "{reply}");
        let tip = term.tooltip.trim_end_matches('.').to_lowercase();
        // "rule" is never underlined, so its tooltip is never shown and is a short summary.
        assert!(term.id == "rule" || term.spoken.to_lowercase().contains(&tip), "{}: the tooltip text is in the spoken definition", term.id);
    }
}

fn code_files(folder: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(folder).unwrap().map(|e| e.unwrap().path()).collect();
    files.sort();
    files
}

fn counted(entries: &[PathBuf]) -> usize {
    entries
        .iter()
        .filter(|p| p.extension().is_some_and(|e| e == "rs"))
        .filter(|p| !matches!(p.file_stem().and_then(|s| s.to_str()), Some("mod" | "main" | "lib")))
        .filter(|p| !p.to_string_lossy().contains("test"))
        .count()
}

/// Each .rs file under `folder` is at most 349 lines with a snake_case name, and each folder holds
/// at most `max_files` code files besides mod.rs, main.rs, lib.rs and tests.
fn check_layout(folder: &Path, max_files: usize) {
    let entries = code_files(folder);
    assert!(counted(&entries) <= max_files, "{folder:?} holds {} code files", counted(&entries));
    for path in entries {
        if path.is_dir() {
            check_layout(&path, 8);
        } else if path.extension().is_some_and(|e| e == "rs") {
            let stem = path.file_stem().unwrap().to_string_lossy().to_string();
            assert!(stem.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'), "{path:?}");
            let lines = std::fs::read_to_string(&path).unwrap().lines().count();
            assert!(lines <= 349, "{path:?} has {lines} lines");
        }
    }
}

fn git(args: &[&str]) -> String {
    let out = std::process::Command::new("git").args(args).current_dir(repo()).output().unwrap();
    assert!(out.status.success(), "git {args:?}");
    String::from_utf8(out.stdout).unwrap()
}

fn untouched(path: &str) -> bool {
    git(&["diff", "--name-only", "main...HEAD", "--", path]).trim().is_empty() && git(&["status", "--porcelain", "--", path]).trim().is_empty()
}

/// Code files on main directly in `folder`, not counting mod.rs.
fn on_main(folder: &str) -> usize {
    git(&["ls-tree", "--name-only", "main", &format!("{folder}/")]).lines().filter(|p| p.ends_with(".rs") && !p.ends_with("/mod.rs")).count()
}

pub fn check_layout_and_paths() {
    check_layout(&crate_dir().join("src/dialog"), 8);
    check_layout(&crate_dir().join("tests/term_help"), 8);
    for folder in ["ui/src/native", "ui/src/native/thread"] {
        let now = counted(&code_files(&repo().join(folder)));
        assert!(now <= on_main(folder), "{folder} holds {now} code files, more than on main");
        check_layout(&repo().join(folder), 8);
    }
    let top = code_files(&crate_dir().join("src")).into_iter().filter(|p| p.extension().is_some_and(|e| e == "rs")).count();
    assert_eq!(top, 8, "no new files loose in voice_rs/src");

    // Every code file this contract added or changed (since the Contract 3 checkpoint).
    let changed = git(&["diff", "--name-only", "55b18f1", "--"]) + &git(&["ls-files", "--others", "--exclude-standard"]);
    for file in changed.lines().filter(|f| !f.starts_with(".agent/")) {
        let path = repo().join(file);
        if !path.is_file() || !file.rsplit('.').next().is_some_and(|e| matches!(e, "rs" | "mjs" | "js" | "swift" | "py")) {
            continue;
        }
        let code = std::fs::read_to_string(&path).unwrap();
        assert!(code.lines().count() <= 349, "{file} has {} lines", code.lines().count());
        no_dash(&code);
    }
    assert!(untouched("ui/Cargo.toml"), "the pill gained a crate");
    assert!(untouched("daemon/src/page_facts.rs"), "page_facts.rs changed");
    assert!(untouched("src/blocker-extension"), "the blocker extension changed");
}
