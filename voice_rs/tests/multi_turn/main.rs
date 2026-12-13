//! multi-turn-voice-router: follow up turns inside the open pill thread reach the router and
//! the block draft as state. Nothing here needs audio, a model or a pill.

mod duration;
mod presence_reply;
mod scripted_router;
mod seals;
mod topic_switch;

use leko_glide::{route_turn, Prompter};
use leko_voice::conversation::Conversation;
use leko_voice::dialog::history::MAX_TURNS;
use leko_voice::dialog::{spec, Dialog};
use leko_voice::spoken_to_written::normalize_written_text;
use scripted_router::{ScriptedRouter, Thread};
use std::path::Path;
use std::process::Command;

pub(crate) fn thread_with_draft() -> Thread {
    let mut thread = Thread::open();
    assert_eq!(thread.say("I want to block something"), spec::node_say("ask_target_kind", &[]));
    thread.say("YouTube Shorts for two hours");
    thread
}

/// "a follow up fills the site and length of the pending block draft"
#[test]
fn a_follow_up_fills_the_site_and_length_of_the_pending_block() {
    let mut thread = Thread::open();
    assert_eq!(thread.say("I want to block something"), spec::node_say("ask_target_kind", &[]));
    assert!(thread.draft().sites.is_empty() && thread.draft().minutes.is_none());
    let reply = thread.say("YouTube Shorts for two hours");
    let draft = thread.draft();
    assert_eq!(draft.sites, vec!["youtube.com/shorts"], "the section stays whole");
    assert_eq!(draft.minutes, Some(120));
    // Rewritten by setup-aware-dialogue-and-actions: a complete tightening command applies at once.
    assert!(reply.starts_with("Blocked YouTube Shorts for 2 hours, until "), "{reply}");
    assert!(draft.applied_rule_id.is_some() && thread.rules.exists(), "the block was saved");
    // Rewritten by glide-layer-bench-and-routing: the router sees a summary of the open block,
    // never the earlier turns themselves.
    let seen = thread.router.seen.lock().unwrap();
    let state = &seen.last().unwrap().state;
    assert!(state.starts_with("Open: A new block is being built."), "the router saw the open block: {state}");
    assert!(state.ends_with("Latest words: YouTube Shorts for 2 hours") && !state.contains("I want to block something"), "{state}");

    // Alone, the same words are not understood.
    let mut alone = Thread::open();
    let reply = alone.say("YouTube Shorts for two hours");
    assert!(alone.ctx.dialog.frame.draft.is_none() && !reply.contains("confirm"), "{reply}");
    println!("a follow up fills the site and length of the pending block: ok");
}

/// "a correction changes the length and keeps the site"
#[test]
fn a_correction_changes_the_length_and_keeps_the_site() {
    let mut thread = thread_with_draft();
    let reply = thread.say("Actually, make it three hours");
    let draft = thread.draft();
    assert_eq!((draft.sites.clone(), draft.minutes), (vec!["youtube.com/shorts".to_string()], Some(180)), "replaced, not added");
    // Rewritten by setup-aware-dialogue-and-actions: the applied rule itself changes.
    assert_eq!(reply, "Done. Blocking YouTube Shorts for 3 hours.");
    let store = leko_core::store::atomic::load(&thread.rules).unwrap();
    assert_eq!(store.rules.len(), 1, "changed, not added");
    assert_eq!(draft.applied_rule_id.as_deref(), Some(store.rules[0].id.as_str()));
    println!("a correction changes the length and keeps the site: ok");
}

/// "add too puts a second site on the same draft"
#[test]
fn add_too_puts_a_second_site_on_the_same_draft() {
    let mut thread = thread_with_draft();
    thread.say("Actually, make it three hours");
    let reply = thread.say("Add Reddit too");
    let draft = thread.draft();
    assert_eq!(draft.sites, vec!["youtube.com/shorts", "reddit.com"]);
    assert_eq!(draft.minutes, Some(180));
    // Rewritten by setup-aware-dialogue-and-actions: the applied rule gains the site at once,
    // so there is exactly one block with both sites and the whole length.
    assert_eq!(reply, "Done. Blocking YouTube Shorts and Reddit for 3 hours.");
    let store = leko_core::store::atomic::load(&thread.rules).unwrap();
    assert_eq!(store.rules.len(), 1);
    let rule = &store.rules[0];
    assert_eq!(serde_json::to_value(&rule.target).unwrap()["sites"], serde_json::json!(["youtube.com/shorts", "reddit.com"]));
    assert_eq!(thread.draft().applied_rule_id.as_deref(), Some(rule.id.as_str()), "the open thread tracks the applied rule");
    println!("add too puts a second site on the same draft: ok");
}

/// "history clears on thread end stop and cancel and survives a hush"
#[test]
fn history_clears_on_thread_end_stop_and_cancel_and_survives_a_hush() {
    let mut thread = thread_with_draft();
    assert_eq!(thread.ctx.dialog.history.len(), 2);

    let mut conv = Conversation::new(false);
    let tag = conv.begin_turn(1);
    assert!(conv.complete(tag, thread.ctx.clone()));
    conv.hush();
    let kept = &conv.context().dialog;
    assert_eq!((kept.history.len(), kept.frame.draft.is_some()), (2, true), "a hush keeps the history and the draft");

    // stop, ptt_cancel and thread_end all end in `reset`, in main.rs and in the pill actions.
    let main = include_str!("../../src/main.rs");
    assert!(main.contains("\"ptt_cancel\" | \"stop\" =>") && main.contains("silence(Silence::Stop,"));
    assert!(main.contains("\"hush\" | \"thread_end\" =>") && main.contains("Silence::ThreadEnd"));
    let actions = include_str!("../../src/conversation/pill_actions.rs");
    assert!(actions.contains("Silence::Stop | Silence::ThreadEnd => conv.reset()"));
    for name in ["thread_end", "stop", "ptt_cancel"] {
        let tag = conv.begin_turn(2);
        assert!(conv.complete(tag, thread.ctx.clone()));
        conv.reset();
        assert!(conv.context().dialog.is_empty(), "{name}: history and draft are empty");
    }

    // The next turn after a clear routes exactly like a first turn.
    let mut after = Thread::open();
    after.ctx = conv.context().clone();
    after.say("YouTube Shorts for two hours");
    let mut first = Thread::open();
    first.say("YouTube Shorts for two hours");
    let prompts = |t: &Thread| t.router.seen.lock().unwrap().iter().map(|r| (r.state.clone(), r.instructions.clone())).collect::<Vec<_>>();
    assert_eq!(prompts(&after), prompts(&first));
    assert!(after.ctx.dialog.frame.draft.is_none(), "no half built block from the closed thread");
    thread.ctx = conv.context().clone();
    assert!(thread.ctx.dialog.is_empty());
    println!("history clears on thread end stop and cancel and survives a hush: ok");
}

/// "history keeps only the last twelve turns"
#[test]
fn history_keeps_only_the_last_twelve_turns() {
    assert_eq!(MAX_TURNS, 12);
    let mut thread = Thread::open();
    for n in 1..=14 {
        thread.say(&format!("weather number {n}"));
    }
    let kept: Vec<String> = thread.ctx.dialog.history.turns().map(|t| t.user.clone()).collect();
    assert_eq!(kept.len(), 12);
    assert_eq!((kept[0].as_str(), kept[11].as_str()), ("weather number 3", "weather number 14"), "the oldest is dropped first");
    // Rewritten by glide-layer-bench-and-routing: the kept turns are never sent to the router.
    thread.say("weather number 15");
    let seen = thread.router.seen.lock().unwrap();
    let state = &seen.last().unwrap().state;
    assert_eq!(state, "weather number 15", "with nothing open the router sees only the words just said");
    assert_eq!(thread.ctx.dialog.history.len(), 12, "the history is still kept for the pill");
    println!("history keeps only the last twelve turns: ok");
}

/// "an empty history routes exactly like today"
#[test]
fn an_empty_history_routes_exactly_like_today() {
    let text = normalize_written_text("I want to block something");
    let direct = ScriptedRouter::default();
    route_turn(&direct, &text, "tier1_outcome", "").unwrap();
    let mut thread = Thread::open();
    let routed = Dialog::default().route(&thread.router, &text).unwrap();
    assert!(routed.calls > 0);
    let prompter = Prompter::default_codes();
    let render = |r: &ScriptedRouter| -> Vec<String> { r.seen.lock().unwrap().iter().map(|q| prompter.format_choice(q).unwrap()).collect() };
    let (today, ours) = (render(&direct), render(&thread.router));
    assert!(!today.is_empty());
    assert_eq!(today, ours, "every prompt is byte for byte the same");
    assert!(thread.router.seen.lock().unwrap().iter().all(|q| q.state == text));

    // The whole turn handler, with no history, sends the same prompts too.
    thread.router.seen.lock().unwrap().clear();
    thread.say("I want to block something");
    assert_eq!(render(&thread.router)[..today.len()], today[..]);
    println!("an empty history routes exactly like today: ok");
}

fn git(root: &Path, args: &[&str]) -> String {
    let out = Command::new("git").args(["-C", root.to_str().unwrap()]).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?} failed");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// "facts blob and blocker extension are untouched and layout rules hold"
#[test]
fn facts_blob_and_blocker_extension_are_untouched_and_layout_rules_hold() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let guarded = ["daemon/src/page_facts.rs", "src/blocker-extension"];
    assert_eq!(git(root, &[&["status", "--porcelain", "--"][..], &guarded].concat()), "", "untouched in the working tree");
    assert_eq!(git(root, &[&["diff", "--name-only", "HEAD", "--"][..], &guarded].concat()), "");

    let dashes = ['\u{2014}', '\u{2013}'];
    let banned = ["utils", "helpers", "misc", "common", "shared", "manager", "temp", "new", "old", "final", "copy", "v2"];
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/dialog");
    // Rewritten by setup-aware-dialogue-and-actions: the cap counts code files, not subfolders,
    // and each feature subfolder holds at most 8 too. mod.rs does not count.
    let mut files = vec![];
    let mut folders = vec![folder.clone()];
    while let Some(dir) = folders.pop() {
        let mut here = 0;
        for path in std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()) {
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                here += usize::from(path.file_name().unwrap() != "mod.rs");
                files.push(path);
            }
        }
        assert!(here <= 8, "at most 8 code files in {}", dir.display());
    }
    for extra in ["src/main.rs", "src/replies.rs", "src/turn_context.rs", "src/lib.rs"] {
        files.push(Path::new(env!("CARGO_MANIFEST_DIR")).join(extra));
    }
    for path in files {
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.lines().count() <= 349, "{} is over the line cap", path.display());
        assert!(!text.contains(dashes), "{} holds an em or en dash", path.display());
        let stem = path.file_stem().unwrap().to_str().unwrap();
        if path.starts_with(&folder) {
            assert!(stem.chars().all(|c| c.is_ascii_lowercase() || c == '_'), "{stem} is not snake_case");
            assert!(stem.split('_').all(|part| !banned.contains(&part)), "{stem} is a catch all name");
        }
    }

    // Everything Maeve says in a full thread is dash free.
    let mut thread = thread_with_draft();
    for text in ["Actually, make it three hours", "Add Reddit too", "something about nothing", "yes"] {
        thread.say(text);
    }
    for said in thread.said.lock().unwrap().iter() {
        assert!(!said.contains(dashes), "{said}");
    }
    println!("facts blob and blocker extension are untouched and layout rules hold: ok");
}
