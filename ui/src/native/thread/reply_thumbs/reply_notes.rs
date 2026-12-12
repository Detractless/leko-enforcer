//! Note mode: a thumb click that sets a rating turns the card's message box into a note box
//! for that reply. Return saves the note as one more line in `reply_ratings.jsonl` (the
//! rating line plus `note`), Esc or an empty Return skips it, and any other way out (a new
//! question, another thumb, the card closing) saves a non-blank note for its own reply.
//! Text already in the box is set aside and comes back afterwards.

use super::reply_ratings::{save_logged, Rated, Rating};
use crate::native::thread::Thread;
use serde_json::Value;
use std::path::Path;

/// The note the box is asking for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NoteAsk {
    pub reply_id: String,
    pub rating: Rating,
    /// The thread's turn count when the note was asked; a new question ends note mode.
    pub serial: u64,
    /// What was in the box before the thumb click.
    pub draft: String,
    /// The rating line the note line extends.
    base: String,
}

impl NoteAsk {
    /// After a thumb click saved `line`: the note to ask for when the click set a rating.
    pub fn after_rating(line: &str, serial: u64, draft: String) -> Option<NoteAsk> {
        let v: Value = serde_json::from_str(line).ok()?;
        let rating = match v["rating"].as_str()? { "up" => Rating::Up, "down" => Rating::Down, _ => return None };
        let reply_id = v["reply_id"].as_str()?.to_string();
        Some(NoteAsk { reply_id, rating, serial, draft, base: line.to_string() })
    }

    /// The saved line for `note`: the rating line with a newer time and the note, ends
    /// trimmed. A blank note gives none.
    pub fn line(&self, note: &str, at_ms: u64) -> Option<String> {
        let note = note.trim();
        if note.is_empty() { return None; }
        let mut v: Value = serde_json::from_str(&self.base).ok()?;
        let old = v["rated_at_ms"].as_u64().unwrap_or(0);
        v["rated_at_ms"] = Value::from(at_ms.max(old + 1));
        v["note"] = Value::from(note);
        Some(v.to_string())
    }
}

/// The box's hint: listening wins, then the note's question, then the plain hint.
pub fn hint(note: Option<&NoteAsk>, dictating: bool) -> &'static str {
    if dictating { return "Listening\u{2026}"; }
    match note.map(|n| n.rating) {
        Some(Rating::Up) => "What was good?",
        Some(Rating::Down) => "What went wrong?",
        _ => "Type a message...",
    }
}

/// The tag beside a reply's thumbs: while its note is being written, and once one is saved.
pub fn tag(rated: &Rated, note: Option<&NoteAsk>) -> Option<&'static str> {
    if note.is_some_and(|n| !rated.id.is_empty() && n.reply_id == rated.id) { return Some("Adding a note \u{b7} Esc to skip"); }
    (rated.noted && rated.rating != Rating::None).then_some("Note saved")
}

/// Asks for a note after a thumb click saved `line`, holding `draft` aside. True when the
/// box turned into a note box.
pub fn ask(thread: &mut Thread, line: &str, draft: String) -> bool {
    let Some(note) = NoteAsk::after_rating(line, thread.serial, draft) else { return false };
    thread.note = Some(note);
    thread.rating_rev += 1;
    true
}

/// Note mode should end on its own: the card is hidden or a new question started.
pub fn stale(thread: &Thread, visible: bool) -> bool {
    thread.note.as_ref().is_some_and(|n| !visible || n.serial != thread.serial)
}

/// Ends note mode. With `keep` a non-blank `typed` note is appended to `reply_ratings.jsonl`
/// in `dir` and its reply shows "Note saved"; a failed save logs one line and still ends
/// the mode. Returns the set-aside draft, or none when no note was asked.
pub fn end(thread: &mut Thread, dir: &Path, typed: &str, keep: bool, at_ms: u64) -> Option<String> {
    let note = thread.note.take()?;
    thread.rating_rev += 1;
    if let Some(line) = keep.then(|| note.line(typed, at_ms)).flatten() {
        if save_logged(dir, &line) { mark_noted(thread, &note.reply_id); }
    }
    Some(note.draft)
}

fn mark_noted(thread: &mut Thread, id: &str) {
    if thread.live.id == id { thread.live.noted = true; }
    let at = thread.turns.iter().position(|t| t.rated.id == id);
    if let Some(t) = at.and_then(|i| thread.turns.get_mut(i)) { t.rated.noted = true; }
}

#[cfg(test)]
mod tests {
    use super::super::reply_ratings::{rate, FILE_NAME};
    use super::*;
    use crate::native::thread::turns::Turn;
    use std::path::PathBuf;

    fn turn(q: &str, r: &str) -> Turn { Turn { query: q.into(), reply: r.into(), ..Default::default() } }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("reply-notes-{tag}-{}-{}", std::process::id(), super::super::reply_ratings::wall_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Two earlier turns and one on the card; returns the thread and the card's turn.
    fn thread_of_three() -> (Thread, Turn) {
        let mut thread = Thread::default();
        for n in 0..2 { thread.land(1000 + n); thread.archive(turn(&format!("q{n}"), &format!("r{n}"))); }
        thread.land(2000);
        (thread, turn("q2", "r2"))
    }

    fn lines(dir: &Path) -> Vec<Value> {
        let text = std::fs::read_to_string(dir.join(FILE_NAME)).unwrap_or_default();
        text.lines().map(|l| serde_json::from_str(l).unwrap()).collect()
    }

    /// Clicks thumb `up` on `block`, saves the rating line, and asks for a note like the window does.
    fn click(thread: &mut Thread, live: &Turn, dir: &Path, block: usize, up: bool, draft: &str) -> bool {
        let line = rate(thread, Some(live.clone()), block, up, 5000).unwrap();
        save_logged(dir, &line);
        ask(thread, &line, draft.into())
    }

    /// AC-001: "a thumb that sets a rating asks for a note"
    #[test]
    fn a_thumb_that_sets_a_rating_asks_for_a_note() {
        let dir = temp_dir("ask");
        let (mut thread, live) = thread_of_three();
        assert!(click(&mut thread, &live, &dir, 2, true, ""), "thumbs up asks");
        let note = thread.note.clone().unwrap();
        assert_eq!((note.reply_id.as_str(), note.rating), ("2000", Rating::Up), "for the card's own reply");
        assert_eq!(hint(Some(&note), false), "What was good?");
        end(&mut thread, &dir, "", false, 5001);
        assert!(click(&mut thread, &live, &dir, 0, false, ""), "thumbs down on an earlier reply asks");
        assert_eq!(thread.note.as_ref().unwrap().reply_id, "1000", "the reply the thumb sits under");
        assert_eq!(hint(thread.note.as_ref(), false), "What went wrong?");
        end(&mut thread, &dir, "", false, 5002);
        assert!(!click(&mut thread, &live, &dir, 0, false, ""), "clearing the rating asks for nothing");
        assert!(thread.note.is_none());
        assert_eq!(hint(None, false), "Type a message...");
        std::fs::remove_dir_all(&dir).unwrap();
        println!("a thumb that sets a rating asks for a note: ok");
    }

    /// AC-002: "return saves the note as one full line and sends nothing"
    #[test]
    fn return_saves_the_note_as_one_full_line_and_sends_nothing() {
        let dir = temp_dir("save");
        let (mut thread, live) = thread_of_three();
        click(&mut thread, &live, &dir, 2, false, "");
        let typed = "  It missed the second step.\nAnd the table was wrong.  ";
        assert_eq!(end(&mut thread, &dir, typed, true, 6000), Some(String::new()), "the box empties");
        let saved = lines(&dir);
        assert_eq!(saved.len(), 2, "the rating line, then exactly one note line");
        let (rating, note) = (&saved[0], &saved[1]);
        for key in ["v", "rating", "reply_id", "query", "reply", "earlier"] {
            assert_eq!(note[key], rating[key], "the note line keeps `{key}`");
        }
        assert_eq!(note["note"].as_str(), Some("It missed the second step.\nAnd the table was wrong."));
        assert!(note["rated_at_ms"].as_u64() > rating["rated_at_ms"].as_u64(), "the note line is newer");
        assert!(note.get("text").is_none() && note.get("type").is_none(), "a saved line, not a message for leko-voice");
        assert!(thread.note.is_none(), "note mode ended");
        assert!(thread.live.noted, "the reply shows Note saved");
        std::fs::remove_dir_all(&dir).unwrap();
        println!("return saves the note as one full line and sends nothing: ok");
    }

    /// AC-003: "esc or an empty return skips the note"
    #[test]
    fn esc_or_an_empty_return_skips_the_note() {
        let dir = temp_dir("skip");
        let (mut thread, live) = thread_of_three();
        click(&mut thread, &live, &dir, 1, true, "");
        assert!(end(&mut thread, &dir, "words typed then Esc", false, 6000).is_some(), "Esc ends note mode");
        click(&mut thread, &live, &dir, 2, true, "");
        assert!(end(&mut thread, &dir, "   \n  ", true, 6001).is_some(), "a blank Return ends note mode");
        assert!(thread.note.is_none());
        let saved = lines(&dir);
        assert_eq!(saved.len(), 2, "only the two rating lines");
        assert!(saved.iter().all(|l| l.get("note").is_none()), "no note line");
        assert_eq!((thread.turns.iter().nth(1).unwrap().rated.rating, thread.live.rating), (Rating::Up, Rating::Up), "ratings kept");
        assert!(end(&mut thread, &dir, "x", true, 6002).is_none(), "nothing to end twice");
        std::fs::remove_dir_all(&dir).unwrap();
        println!("esc or an empty return skips the note: ok");
    }

    /// AC-004: "a draft typed before the thumb comes back"
    #[test]
    fn a_draft_typed_before_the_thumb_comes_back() {
        let dir = temp_dir("draft");
        let (mut thread, live) = thread_of_three();
        click(&mut thread, &live, &dir, 2, true, "half a message\nsecond line");
        assert_eq!(end(&mut thread, &dir, "great answer", true, 6000).as_deref(), Some("half a message\nsecond line"), "after a save");
        click(&mut thread, &live, &dir, 2, false, "another draft");
        assert_eq!(end(&mut thread, &dir, "", false, 6001).as_deref(), Some("another draft"), "after a skip");
        let notes: Vec<&str> = lines(&dir).iter().filter_map(|l| l["note"].as_str().map(|_| "")).collect();
        assert_eq!(notes.len(), 1);
        assert!(!std::fs::read_to_string(dir.join(FILE_NAME)).unwrap().contains("draft"), "the draft is never saved");
        std::fs::remove_dir_all(&dir).unwrap();
        println!("a draft typed before the thumb comes back: ok");
    }

    /// AC-005: "a note left half way is saved for its own reply"
    #[test]
    fn a_note_left_half_way_is_saved_for_its_own_reply() {
        let dir = temp_dir("half");
        let (mut thread, live) = thread_of_three();
        click(&mut thread, &live, &dir, 0, false, "");
        assert!(!stale(&thread, true), "still open while the card shows");
        // Another reply's thumb: the window ends the open note first, then rates.
        end(&mut thread, &dir, "first reply was off", true, 6000);
        click(&mut thread, &live, &dir, 2, true, "");
        let saved = lines(&dir);
        assert_eq!(saved[1]["reply_id"].as_str(), Some("1000"), "saved for the reply it was written for");
        assert_eq!(saved[1]["note"].as_str(), Some("first reply was off"));
        assert_eq!(saved[2]["reply_id"].as_str(), Some("2000"), "then the other reply's rating");
        thread.serial += 1;
        assert!(stale(&thread, true), "a new question ends note mode");
        end(&mut thread, &dir, "half note", true, 6001);
        assert_eq!(lines(&dir).last().unwrap()["reply_id"].as_str(), Some("2000"));
        click(&mut thread, &live, &dir, 1, true, "");
        assert!(stale(&thread, false), "the card closing ends note mode");
        // The same thumb again: the note goes first, so the clearing line stays the newest.
        end(&mut thread, &dir, "keep me", true, 6002);
        rate(&mut thread, Some(live.clone()), 1, true, 6003).map(|l| save_logged(&dir, &l));
        let saved = lines(&dir);
        let last_two: Vec<_> = saved[saved.len() - 2..].iter().map(|l| (l["note"].as_str(), l["rating"].as_str().unwrap())).collect();
        assert_eq!(last_two, [(Some("keep me"), "up"), (None, "cleared")]);
        std::fs::remove_dir_all(&dir).unwrap();
        println!("a note left half way is saved for its own reply: ok");
    }

    /// AC-006: "the hint names the note and listening wins"
    #[test]
    fn the_hint_names_the_note_and_listening_wins() {
        let up = NoteAsk { rating: Rating::Up, ..NoteAsk::default() };
        let down = NoteAsk { rating: Rating::Down, ..NoteAsk::default() };
        assert_eq!(hint(Some(&up), true), "Listening\u{2026}");
        assert_eq!(hint(Some(&down), true), "Listening\u{2026}");
        assert_eq!(hint(None, true), "Listening\u{2026}");
        assert_eq!(hint(Some(&up), false), "What was good?");
        assert_eq!(hint(Some(&down), false), "What went wrong?");
        let dir = temp_dir("dictate");
        let (mut thread, live) = thread_of_three();
        click(&mut thread, &live, &dir, 2, true, "");
        let dictated = crate::native::footer::mode::fill_text("", "clear and short");
        end(&mut thread, &dir, &dictated, true, 6000);
        assert_eq!(lines(&dir)[1]["note"].as_str(), Some("clear and short"), "dictated words save as the note");
        std::fs::remove_dir_all(&dir).unwrap();
        println!("the hint names the note and listening wins: ok");
    }

    /// AC-008: "a failed note save logs one line and ends note mode"
    #[test]
    fn a_failed_note_save_logs_one_line_and_ends_note_mode() {
        let dir = temp_dir("fail");
        let (mut thread, live) = thread_of_three();
        click(&mut thread, &live, &dir, 2, true, "draft");
        let gone = dir.join("no-such-folder");
        assert_eq!(end(&mut thread, &gone, "lost words", true, 6000).as_deref(), Some("draft"), "the draft still comes back");
        assert!(thread.note.is_none(), "note mode ended");
        assert!(!thread.live.noted, "no Note saved tag for a note that was not saved");
        assert!(!gone.exists(), "no folder is made");
        let path = dir.join(FILE_NAME);
        let before = std::fs::read_to_string(&path).unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o444)).unwrap();
        click(&mut thread, &live, &dir, 1, true, "");
        assert!(end(&mut thread, &dir, "read-only", true, 6001).is_some());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), before, "the file is untouched");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        println!("a failed note save logs one line and ends note mode: ok");
    }

    /// AC-009: "the note work keeps the layout rules"
    #[test]
    fn the_note_work_keeps_the_layout_rules() {
        use std::process::Command;
        let ui = Path::new(env!("CARGO_MANIFEST_DIR"));
        let native = ui.join("src/native");
        let touched = ["app.rs", "card_layers.rs", "footer/footer_window.rs", "footer/mode.rs", "footer/layout.rs",
            "thread/mod.rs", "thread/bubble_layers.rs", "thread/reply_thumbs/reply_notes.rs",
            "thread/reply_thumbs/reply_ratings.rs", "thread/reply_thumbs/thumb_row.rs"];
        for f in touched {
            let n = std::fs::read_to_string(native.join(f)).unwrap().lines().count();
            assert!(n <= 350, "{f} has {n} lines");
        }
        for dir in ["footer", "thread/reply_thumbs"] {
            let code = std::fs::read_dir(native.join(dir)).unwrap().filter_map(Result::ok)
                .filter(|e| e.path().extension().is_some_and(|x| x == "rs") && e.file_name() != "mod.rs").count();
            assert!(code <= 8, "{dir} holds {code} code files");
        }
        let repo = ui.parent().unwrap();
        let git = |args: &[&str]| {
            let out = Command::new("git").args(args).current_dir(repo).output().expect("git runs");
            assert!(out.status.success(), "git {args:?} failed");
            out.stdout
        };
        assert_eq!(std::fs::read(repo.join("Cargo.lock")).unwrap(), git(&["show", "HEAD:Cargo.lock"]), "no new crate");
        let base = String::from_utf8(git(&["merge-base", "HEAD", "main"])).unwrap();
        let changed = git(&["diff", "--name-only", base.trim(), "--", "voice_rs", "daemon"]);
        assert!(changed.is_empty(), "leko-voice or the daemon changed: {}", String::from_utf8_lossy(&changed));
        println!("the note work keeps the layout rules: ok");
    }
}
