//! Runs the helper program for the Browse page and takes its answers back. A search, a look at one
//! model and the add of a found model each run `leko-model-ask` off the main thread; the answer is
//! one line of JSON that the controller reads at its next redraw. Only the newest search may change
//! the page (`Browse::answer`); a page that was closed drops what comes after it, and an add that
//! was started still ends well. The bar holds no key store: the add words carry no key.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;

use super::search_state::{Got, Query};
use crate::native::controller::Controller;
use crate::native::model_strip::model_states::{About, Entry, State, Via};
use crate::native::model_strip::strip_lists::{Open, Page};
use crate::native::settings_pages::add_model::form::{form_lines::reason_line, form_send::helper_path};
use crate::native::settings_pages::one_model::Candidate;
use crate::native::settings_pages::page_rows::Action;
use crate::native::thread::corner_menu::Hot;
use serde_json::{json, Value};

/// What a run was for, so an add is finished even when its page was left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tag { Look, Add, About }

struct Reply { run: u64, tag: Tag, ok: bool, why: String, id: String, value: Value }

/// The facts learned in this run of the app for a model added before they were kept, by its Hugging
/// Face name, and the names already asked about (each is asked once; offline leaves the lines out).
static LEARNED: Mutex<Vec<(String, About)>> = Mutex::new(Vec::new());
static ASKED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The facts learned for `repo`, if any.
pub fn learned(repo: &str) -> Option<About> {
    LEARNED.lock().unwrap_or_else(|p| p.into_inner()).iter().find(|l| l.0 == repo).map(|l| l.1.clone())
}

static DONE: Mutex<Vec<Reply>> = Mutex::new(Vec::new());
static NEXT_RUN: AtomicU64 = AtomicU64::new(1);
static FLYING: AtomicUsize = AtomicUsize::new(0);

fn run(program: &Path, args: &[String], input: Option<String>) -> (bool, String, Value) {
    let spawned = Command::new(program).args(args).stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
    let Ok(mut child) = spawned else { return (false, "not_started".into(), Value::Null) };
    if let (Some(mut stdin), Some(text)) = (child.stdin.take(), input) { let _ = stdin.write_all(text.as_bytes()); }
    let Ok(out) = child.wait_with_output() else { return (false, "not_started".into(), Value::Null) };
    let text = String::from_utf8_lossy(&out.stdout);
    let Some(value) = text.lines().rev().find(|l| !l.trim().is_empty()).and_then(|l| serde_json::from_str::<Value>(l).ok()) else { return (false, "not_started".into(), Value::Null) };
    let ok = value["ok"].as_bool() == Some(true) && out.status.success();
    (ok, value["why"].as_str().unwrap_or("service_error").to_string(), value)
}

/// Starts the helper with `args` (and `input` on its input) and gives the number of the run.
fn start(tag: Tag, args: Vec<String>, input: Option<String>) -> u64 {
    let (program, number) = (helper_path(), NEXT_RUN.fetch_add(1, Ordering::Relaxed));
    FLYING.fetch_add(1, Ordering::Relaxed);
    std::thread::spawn(move || {
        let (ok, why, value) = run(&program, &args, input);
        let id = value["id"].as_str().unwrap_or_default().to_string();
        DONE.lock().unwrap_or_else(|p| p.into_inner()).push(Reply { run: number, tag, ok, why, id, value });
        FLYING.fetch_sub(1, Ordering::Relaxed);
    });
    number
}

fn words(query: &Query) -> Vec<String> {
    match query {
        Query::Popular => vec!["search".into()],
        Query::Search(text) => vec!["search".into(), text.clone()],
        Query::Exact(repo) => vec!["about".into(), repo.clone()],
    }
}

/// The page of a model the helper described: its facts, the words that add it, and why it cannot
/// be added when that is so (3: too big for this Mac, 4: it needs more than this page can do).
fn candidate_of(v: &Value) -> Option<Candidate> {
    let text = |from: &Value, k: &str| from.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let (repo, name) = (text(v, "repo"), text(v, "name"));
    if repo.is_empty() { return None; }
    let facts = v.get("about").cloned().unwrap_or_default();
    let bytes = v.get("bytes").and_then(Value::as_u64).unwrap_or(0);
    let about = About { maker: text(&facts, "maker"), author: text(&facts, "author"), since: text(&facts, "since"), license: text(&facts, "license"), description: text(&facts, "description"),
        repo: repo.clone(), file: text(v, "file"), bytes, tested: facts["tested"] == true || v["tested"] == true, ..Default::default() };
    let mut add = json!({ "kind": "hub", "name": name, "repo": repo, "revision": text(v, "revision"), "file": text(v, "file"), "bytes": bytes, "sha256": text(v, "sha256"), "about": facts });
    let complete = ["revision", "file", "sha256"].iter().all(|k| !text(v, k).is_empty()) && bytes > 0;
    let too_big = v["too_big"] == true;
    // One true cause each: 3 too big, 5 no room on the disk, 6 in several parts, 4 anything else.
    let block = if too_big { 3 } else if v["add"] == "no_room" { 5 } else if v["add"] == "split_files" { 6 } else if v["add"] != "ok" || !complete { 4 } else { 0 };
    if block != 0 { add = Value::Null; }
    let entry = Entry { id: repo, name, device: true, state: State::Missing, via: Via::Nothing, about };
    Some(Candidate { entry, words: if add.is_null() { String::new() } else { add.to_string() }, block })
}

impl Controller {
    /// True while a search waits for its pause or the helper works, so the app keeps redrawing.
    pub fn browse_waiting(&self) -> bool {
        let lists = &self.thread.menu.lists;
        let mine = lists.one.adding.is_some() || (lists.page == Page::Browse && lists.browse.pending());
        mine || (FLYING.load(Ordering::Relaxed) > 0 && matches!(lists.page, Page::Browse | Page::One))
    }

    /// Reads each answer that came and starts the search that is due. Called at every redraw.
    pub fn browse_poll(&mut self, now: f64) {
        let done = std::mem::take(&mut *DONE.lock().unwrap_or_else(|p| p.into_inner()));
        for reply in done {
            match reply.tag {
                Tag::Add => self.add_answer(&reply),
                Tag::About => {
                    if let (true, Some(c)) = (reply.ok, candidate_of(&reply.value)) {
                        LEARNED.lock().unwrap_or_else(|p| p.into_inner()).push((c.entry.id, About { path: String::new(), file: String::new(), bytes: 0, ..c.entry.about }));
                    }
                }
                Tag::Look => {
                    let lists = &mut self.thread.menu.lists;
                    if lists.page != Page::Browse { continue; }
                    match lists.browse.answer(reply.run, reply.ok, &reply.why, &reply.value) {
                        Got::Shown => lists.settle_browse(true),
                        Got::Found => match candidate_of(&reply.value).map(|mut c| {
                            // The list knows if Leko has tried the model; the page says so.
                            c.entry.about.tested |= lists.browse.hits.iter().any(|h| h.repo == c.entry.id && h.tested);
                            c
                        }) {
                            // A model already added shows its own page, with Remove; Back returns to Browse.
                            Some(cand) if lists.open_added(&cand.entry.id) => { self.thread.menu.hot = Hot::None; }
                            Some(cand) => { lists.open_candidate(cand); self.thread.menu.hot = Hot::None; }
                            None => { lists.browse.answer(reply.run, false, "service_error", &Value::Null); }
                        },
                        Got::Old => {}
                    }
                }
            }
        }
        let lists = &mut self.thread.menu.lists;
        lists.settle_browse(false); // a shorter list is never left scrolled past its end
        // The page of a hub model added before its facts were kept: ask once for them.
        if lists.page == Page::One && lists.one.cand.is_none() {
            let bare = lists.one_entry().filter(|e| { let a = &e.about; e.device && !a.repo.is_empty() && a.maker.is_empty() && a.since.is_empty() && a.description.is_empty() });
            if let Some(e) = bare {
                let mut asked = ASKED.lock().unwrap_or_else(|p| p.into_inner());
                if !asked.contains(&e.about.repo) {
                    asked.push(e.about.repo.clone());
                    start(Tag::About, words(&Query::Exact(e.about.repo.clone())), None);
                }
            }
        }
        if lists.page != Page::Browse || lists.open != Open::Menu { return; }
        if let Some(query) = lists.browse.due(now) {
            let run = start(Tag::Look, words(&query), None);
            lists.browse.started(run, query);
        }
    }

    /// A tap on a Browse row or on a button of a model's page that Browse leads to.
    pub fn browse_tap(&mut self, action: Action, now: f64) {
        let lists = &mut self.thread.menu.lists;
        match action {
            Action::Retry => lists.browse.search_now(now),
            Action::Hit(i) => {
                let Some(repo) = lists.browse.hits.get(i).map(|h| h.repo.clone()) else { return };
                let run = start(Tag::Look, words(&Query::Exact(repo.clone())), None);
                lists.browse.started(run, Query::Exact(repo));
            }
            Action::Add => {
                let Some(cand) = lists.one.cand.clone().filter(|c| c.block == 0 && lists.one.adding.is_none()) else { return };
                lists.one.adding = Some(start(Tag::Add, vec!["add".into()], Some(cand.words)));
                lists.one.error.clear();
            }
            _ => {}
        }
    }

    /// An add finished. A model added is looked for and its download asked for, once; a model that
    /// was not says why on its page while that page is still open.
    fn add_answer(&mut self, reply: &Reply) {
        let lists = &mut self.thread.menu.lists;
        let mine = lists.one.adding == Some(reply.run);
        if !reply.ok {
            if mine { (lists.one.adding, lists.one.error) = (None, reason_line(&reply.why, &[])); }
            return;
        }
        if mine { lists.one = Default::default(); if lists.page == Page::One { lists.show_models_page(); } }
        self.thread.menu.hot = Hot::None;
        self.post("check_models");
        if !reply.id.is_empty() { self.post(&format!("get_model_{}", reply.id)); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::search_state::{Hit, Phase};
    use crate::native::settings_pages::add_model::form::form_send::{use_helper, ONE_AT_A_TIME};
    use crate::native::settings_pages::one_model::fixtures::{mixed, models_page};
    use std::os::unix::fs::PermissionsExt;

    /// A stand-in helper: it keeps its words one run to a line and answers every run with `line`.
    fn stand_in(dir: &Path, line: &str) -> std::path::PathBuf {
        let exe = dir.join("helper.sh");
        std::fs::write(&exe, format!("#!/bin/sh\necho \"$*\" >> '{d}/runs'\ncat > /dev/null\necho '{line}'\n", d = dir.display())).unwrap();
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        exe
    }

    fn poll_until(c: &mut Controller, done: impl Fn(&Controller) -> bool) {
        for i in 0..200 {
            c.browse_poll(100.0 + i as f64);
            if done(c) { return; }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        panic!("the stand-in program never answered");
    }

    #[test]
    fn a_tapped_model_opens_its_page_and_add_starts_one_run_and_posts_the_two_words() {
        let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|p| p.into_inner());
        let dir = std::env::temp_dir().join(format!("leko-browse-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(&dir).unwrap();
        let line = r#"{"ok":true,"repo":"a/B-GGUF","name":"B","id":"own-b","about":{"maker":"A"},"add":"ok","too_big":false,"revision":"r","file":"b.gguf","bytes":5,"sha256":"s"}"#;
        use_helper(Some(stand_in(&dir, line)));
        let mut c = models_page(mixed());
        c.thread.menu.lists.open_browse(0.0);
        // The page asks for the popular list first; let that run end, then show one model.
        poll_until(&mut c, |c| !c.thread.menu.lists.browse.pending());
        let lists = &mut c.thread.menu.lists;
        lists.browse.phase = Phase::Ready;
        lists.browse.hits = vec![Hit { repo: "a/B-GGUF".into(), name: "B".into(), maker: "A".into(), author: "A".into(), size: "5 MB".into(), too_big: false, no_room: false, parts: false, gated: false, tested: false, since: String::new() }];
        // Row 0 is the box and row 1 the model: a tap opens the model's page.
        c.menu_row(1, 10.0);
        poll_until(&mut c, |c| c.thread.menu.lists.page == Page::One);
        assert_eq!(c.thread.menu.lists.title(), "B");
        // Add starts one run; a second Add while it works starts nothing; the answer posts two words.
        let add = c.thread.menu.lists.page_rows().iter().filter_map(|r| r.tap()).position(|a| a == Action::Add).unwrap();
        c.menu_row(add, 20.0);
        c.menu_row(add, 21.0);
        poll_until(&mut c, |c| c.thread.menu.lists.page != Page::One);
        assert_eq!(c.take_posts(), ["check_models", "get_model_own-b"]);
        let runs = std::fs::read_to_string(dir.join("runs")).unwrap();
        assert_eq!(runs.lines().collect::<Vec<_>>(), ["search", "about a/B-GGUF", "add"], "the popular list, one look and one add, no more");
        use_helper(None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn arrow_keys_return_and_escape_work_on_the_wide_pages() {
        let mut c = models_page(mixed());
        c.thread.menu.lists.open_browse(0.0);
        let hit = |n: &str| Hit { repo: format!("a/{n}"), name: n.into(), maker: "A".into(), author: "A".into(), size: "about 5.7 GB".into(), too_big: false, no_room: false, parts: false, gated: false, tested: false, since: "2025-04-29".into() };
        c.thread.menu.lists.browse.phase = Phase::Ready;
        c.thread.menu.lists.browse.hits = vec![hit("One"), hit("Two"), hit("Three")];
        let before = c.thread.menu.lists.browse.text.clone();
        for (code, row) in [(125, 0), (125, 1), (125, 2), (126, 1)] {
            assert_eq!(c.browse_key(code, None, 1.0), Some(true));
            assert_eq!(c.thread.menu.hot, Hot::Row(row), "key {code}");
        }
        assert_eq!(c.thread.menu.lists.browse.text, before, "an arrow types nothing into the box");
        assert_eq!(c.browse_key(53, None, 2.0), None, "Esc is left to the page to step back");
        c.thread.menu.hot = Hot::None;
        assert_eq!(c.browse_key(36, None, 3.0), Some(true), "Return with no lit row searches now");
    }

    #[test]
    fn return_escape_and_the_down_arrow_from_the_box_do_what_they_did() {
        let mut c = models_page(mixed());
        c.thread.menu.lists.open_browse(0.0);
        c.thread.menu.lists.browse.boxed = true;
        c.thread.menu.lists.browse.phase = Phase::Ready;
        let hit = |n: &str| Hit { repo: format!("a/{n}"), name: n.into(), maker: "A".into(), author: "A".into(), size: "about 5.7 GB".into(), too_big: false, no_room: false, parts: false, gated: false, tested: false, since: String::new() };
        c.thread.menu.lists.browse.hits = vec![hit("One"), hit("Two")];
        c.thread.menu.lists.browse.set_words("qw", 1.0);
        // Return from the box searches now, with no pause and no line break in the box.
        assert_eq!(c.browse_key(36, None, 2.0), Some(true));
        assert_eq!(c.thread.menu.lists.browse.phase, Phase::Loading);
        assert_eq!(c.thread.menu.lists.browse.due(2.0), Some(Query::Search("qw".into())));
        // Esc is left to the page to step back; the down arrow moves into the list.
        assert_eq!(c.browse_key(53, None, 3.0), None);
        c.thread.menu.lists.browse.phase = Phase::Ready;
        assert_eq!((c.browse_key(125, None, 4.0), c.thread.menu.hot), (Some(true), Hot::Row(0)));
        assert_eq!((c.browse_key(125, None, 5.0), c.thread.menu.hot), (Some(true), Hot::Row(1)));
        // Letters, Backspace, side arrows, Space and the command keys (select all, copy, cut, paste) are the box's own.
        c.thread.menu.hot = Hot::None;
        for code in [0u16, 51, 123, 124, 49, 0, 8, 7, 9] {
            assert_eq!(c.browse_key(code, Some('a'), 6.0), Some(false), "key {code}");
        }
        assert_eq!(c.thread.menu.lists.browse.text, "qw", "the page types nothing itself while the box is open");
    }

    #[test]
    fn a_pasted_name_or_link_still_adds_by_exact_name() {
        let mut c = models_page(mixed());
        c.thread.menu.lists.open_browse(0.0);
        c.thread.menu.lists.browse.boxed = true;
        // A link pasted into the box, with the line break a copy often brings, asks for that one model.
        assert_eq!(c.browse_words("https://huggingface.co/a/B-GGUF\n", 1.0).as_deref(), Some("https://huggingface.co/a/B-GGUF"), "the box is given the link without its line break");
        assert_eq!(c.thread.menu.lists.browse.query(), Query::Exact("a/B-GGUF".into()));
        assert!(!c.browse_paste("x", 2.0), "the box pastes by itself, the page adds nothing twice");
        // A whole page of text is cut to one line of at most 200 characters before it is searched.
        let kept = c.browse_words(&format!("{}\nmore\n{}", "word ".repeat(1000), "x".repeat(5000)), 3.0).unwrap();
        assert!(kept.chars().count() <= 200 && !kept.contains('\n'));
        assert_eq!(c.thread.menu.lists.browse.text, kept);
        // With no box open a paste goes in the same way.
        c.thread.menu.lists.browse.boxed = false;
        c.thread.menu.lists.browse.text.clear();
        assert!(c.browse_paste("https://huggingface.co/a/B-GGUF\nsecond", 4.0));
        assert_eq!(c.thread.menu.lists.browse.query(), Query::Exact("a/B-GGUF".into()));
    }

    #[test]
    fn a_described_model_becomes_a_page_that_can_be_added_or_says_why_not() {
        let ok = json!({ "ok": true, "repo": "a/B-GGUF", "name": "B", "about": { "maker": "A" }, "add": "ok", "too_big": false, "revision": "r", "file": "b.gguf", "bytes": 5, "sha256": "s", "size": "5 MB" });
        let c = candidate_of(&ok).unwrap();
        assert_eq!((c.block, c.entry.id.as_str(), c.entry.about.maker.as_str()), (0, "a/B-GGUF", "A"));
        let words: Value = serde_json::from_str(&c.words).unwrap();
        assert_eq!((words["kind"].as_str(), words["file"].as_str()), (Some("hub"), Some("b.gguf")));
        assert!(!c.words.contains("key"), "no key is in the words");
        let big = json!({ "ok": true, "repo": "a/Big", "name": "Big", "add": "no_memory", "too_big": true });
        assert_eq!(candidate_of(&big).map(|c| (c.block, c.words)), Some((3, String::new())));
        let other = json!({ "ok": true, "repo": "a/Odd", "name": "Odd", "add": "no_gguf", "too_big": false });
        assert_eq!(candidate_of(&other).map(|c| c.block), Some(4));
        let (split, room) = (json!({ "ok": true, "repo": "a/S", "name": "S", "add": "split_files" }), json!({ "ok": true, "repo": "a/R", "name": "R", "add": "no_room" }));
        assert_eq!((candidate_of(&split).map(|c| c.block), candidate_of(&room).map(|c| c.block)), (Some(6), Some(5)), "each cause has its own block");
        assert!(candidate_of(&json!({ "ok": true })).is_none());
        assert!(candidate_of(&json!({ "ok": true, "repo": "a/T", "about": { "tested": true } })).is_some_and(|c| c.entry.about.tested), "tested is carried");
        // A hub model added before its facts were kept learns them once and shows them from memory.
        assert!(learned("a/never-asked").is_none());
    }
}
