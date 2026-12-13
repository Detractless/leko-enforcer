//! The rating rule and the saved history. Each reply gets one id when it lands on the card;
//! each thumb click toggles its rating and appends one JSON line to `reply_ratings.jsonl`
//! with the full question, reply and the earlier turns, oldest first. The file is only ever
//! appended to: never rewritten or truncated.

use crate::native::thread::turns::Turn;
use crate::native::thread::Thread;
use serde_json::json;
use std::io::Write;
use std::path::Path;

pub const FILE_NAME: &str = "reply_ratings.jsonl";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Rating { #[default] None, Up, Down }

impl Rating {
    /// The rating after a click on the up (`up`) or down thumb: the same thumb again clears it.
    pub fn after_click(self, up: bool) -> Rating {
        match (self, up) {
            (Rating::Up, true) | (Rating::Down, false) => Rating::None,
            (_, true) => Rating::Up,
            (_, false) => Rating::Down,
        }
    }

    pub fn word(self) -> &'static str {
        match self { Rating::Up => "up", Rating::Down => "down", Rating::None => "cleared" }
    }
}

/// One reply's id and current rating.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rated {
    pub id: String,
    pub rating: Rating,
    /// A note for this reply was saved.
    pub noted: bool,
    /// The voice turn that made this reply, 0 when the card did not say.
    pub turn_id: u64,
}

/// Hands out reply ids: the millisecond a reply landed, with `-2`, `-3` added when that
/// millisecond (or an earlier one, if the clock stepped back) was already used.
#[derive(Clone, Debug, Default)]
pub struct ReplyIds { last_ms: u64, repeat: u32 }

impl ReplyIds {
    pub fn next(&mut self, at_ms: u64) -> String {
        if at_ms > self.last_ms {
            (self.last_ms, self.repeat) = (at_ms, 1);
            return at_ms.to_string();
        }
        self.repeat += 1;
        format!("{}-{}", self.last_ms, self.repeat)
    }
}

/// Milliseconds since 1970 on this Mac's clock.
pub fn wall_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// One saved line, without its newline.
pub fn line(rated: &Rated, query: &str, reply: &str, earlier: &[(String, String)], at_ms: u64) -> String {
    let earlier: Vec<_> = earlier.iter().map(|(q, r)| json!({ "query": q, "reply": r })).collect();
    json!({ "v": 1, "rated_at_ms": at_ms, "rating": rated.rating.word(), "reply_id": rated.id, "turn_id": rated.turn_id,
        "query": query, "reply": reply, "earlier": earlier }).to_string()
}

/// One saved line read back: its rating word, reply id and turn id. Rows saved before the turn id
/// existed read with turn id 0. Nothing in the pill's run path reads the file; the voice side
/// does with its own copy of this rule.
pub fn read_row(text: &str) -> Option<(String, String, u64)> {
    let row: serde_json::Value = serde_json::from_str(text.trim()).ok()?;
    let word = row.get("rating")?.as_str()?.to_string();
    let id = row.get("reply_id").and_then(|v| v.as_str()).unwrap_or_default().to_string();
    Some((word, id, row.get("turn_id").and_then(|v| v.as_u64()).unwrap_or(0)))
}

/// A thumb click on block `block`: the earlier turns are blocks `0..len`, the card's own
/// turn `live` is block `len`. Toggles that reply's rating and returns the line to save.
pub fn rate(thread: &mut Thread, live: Option<Turn>, block: usize, up: bool, at_ms: u64) -> Option<String> {
    let earlier: Vec<(String, String)> = thread.turns.iter().take(block).map(|t| (t.query.clone(), t.plain_text())).collect();
    let n = thread.turns.len();
    let (query, reply, rated) = if block < n {
        let t = thread.turns.get_mut(block)?;
        (t.query.clone(), t.plain_text(), &mut t.rated)
    } else if block == n {
        let t = live?;
        (t.query.clone(), t.plain_text(), &mut thread.live)
    } else {
        return None;
    };
    if rated.id.is_empty() { rated.id = thread.ids.next(at_ms); }
    rated.rating = rated.rating.after_click(up);
    let out = line(rated, &query, &reply, &earlier, at_ms);
    thread.rating_rev += 1;
    Some(out)
}

/// Appends `line` and a newline in one write. The file is opened for appending only, so a
/// failure leaves every earlier line as it was. The error is one line, ready to log.
pub fn append(path: &Path, line: &str) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("[leko-pill] reply thumbs: rating not saved to {}: {e}", path.display()).replace('\n', " ");
    let mut file = std::fs::OpenOptions::new().append(true).create(true).open(path).map_err(fail)?;
    file.write_all(format!("{line}\n").as_bytes()).map_err(fail)
}

/// Appends to `reply_ratings.jsonl` in `dir`; a failure is logged as one line and the
/// thumb keeps showing the new rating. True when the line was saved.
pub fn save_logged(dir: &Path, line: &str) -> bool {
    append(&dir.join(FILE_NAME), line).map_err(|e| eprintln!("{e}")).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;
    use std::path::PathBuf;

    fn turn(q: &str, r: &str) -> Turn { Turn { query: q.into(), reply: r.into(), ..Default::default() } }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("reply-thumbs-{tag}-{}-{}", std::process::id(), wall_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A thread with three earlier turns and one on the card, each landed at its own time.
    fn thread_of_four() -> (Thread, Turn) {
        let mut thread = Thread::default();
        for n in 0..3 { thread.land(1000 + n); thread.archive(turn(&format!("q{n}"), &format!("r{n}"))); }
        thread.land(2000);
        (thread, turn("q3", "r3"))
    }

    /// AC-019: "a rating row carries the turn id and older rows still load"
    #[test]
    fn a_rating_row_carries_the_turn_id_and_older_rows_still_load() {
        let (mut thread, live) = thread_of_four();
        thread.live.turn_id = 42;
        let saved = rate(&mut thread, Some(live), 3, false, 8000).unwrap();
        assert_eq!(read_row(&saved), Some(("down".to_string(), "2000".to_string(), 42)));
        let older = r#"{"v":1,"rated_at_ms":5,"rating":"up","reply_id":"1000","query":"q","reply":"r","earlier":[]}"#;
        assert_eq!(read_row(older), Some(("up".to_string(), "1000".to_string(), 0)), "a row with no turn id reads as 0");
        assert_eq!(read_row("{\"torn"), None);
        println!("a rating row carries the turn id and older rows still load: ok");
    }

    /// AC-002: "a second click clears and the other thumb switches"
    #[test]
    fn a_second_click_clears_and_the_other_thumb_switches() {
        assert_eq!(Rating::None.after_click(true), Rating::Up);
        assert_eq!(Rating::Up.after_click(true), Rating::None);
        assert_eq!(Rating::Up.after_click(false), Rating::Down);
        assert_eq!(Rating::Down.after_click(false), Rating::None);
        assert_eq!(Rating::Down.after_click(true), Rating::Up);
        let (mut thread, live) = thread_of_four();
        let words: Vec<String> = [true, true, true, false, false].iter()
            .map(|&up| rate(&mut thread, Some(live.clone()), 1, up, 5000).unwrap())
            .map(|l| serde_json::from_str::<Value>(&l).unwrap()["rating"].as_str().unwrap().to_string()).collect();
        assert_eq!(words, ["up", "cleared", "up", "down", "cleared"]);
        assert_eq!(thread.turns.iter().nth(1).unwrap().rated.rating, Rating::None);
        rate(&mut thread, Some(live.clone()), 3, false, 5000).unwrap();
        assert_eq!(thread.live.rating, Rating::Down, "the card's own reply holds one rating");
        assert_eq!(thread.rating_rev, 6, "every click asks the view to redraw the thumbs");
        println!("a second click clears and the other thumb switches: ok");
    }

    /// AC-004: "each click appends one full line with the earlier turns in order"
    #[test]
    fn each_click_appends_one_full_line_with_the_earlier_turns_in_order() {
        let (mut thread, _) = thread_of_four();
        let (long_q, long_r) = ("why ".repeat(1500), format!("{}\n\"quoted\"\tend", "word ".repeat(2000)));
        let mut live = turn(&long_q, &long_r);
        live.rows = vec![vec!["a".into(), "b".into()]];
        let dir = temp_dir("append");
        let path = dir.join(FILE_NAME);
        let first = rate(&mut thread, Some(live.clone()), 3, true, 7000).unwrap();
        append(&path, &first).unwrap();
        let second = rate(&mut thread, Some(live.clone()), 1, false, 7001).unwrap();
        append(&path, &second).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2, "one line per click");
        assert!(text.starts_with(&format!("{first}\n")), "the first line is kept as written");
        let a: Value = serde_json::from_str(lines[0]).unwrap();
        assert_eq!((a["v"].as_i64(), a["rated_at_ms"].as_u64(), a["rating"].as_str()), (Some(1), Some(7000), Some("up")));
        assert_eq!(a["reply_id"].as_str(), Some("2000"));
        assert_eq!(a["query"].as_str(), Some(long_q.as_str()), "the full question, not the cut preview");
        assert_eq!(a["reply"].as_str(), Some(live.plain_text().as_str()), "the full reply with its table");
        assert_eq!(a["reply"].as_str().unwrap().chars().count(), live.plain_text().chars().count());
        let earlier: Vec<(&str, &str)> = a["earlier"].as_array().unwrap().iter()
            .map(|e| (e["query"].as_str().unwrap(), e["reply"].as_str().unwrap())).collect();
        assert_eq!(earlier, [("q0", "r0"), ("q1", "r1"), ("q2", "r2")], "oldest first");
        let b: Value = serde_json::from_str(lines[1]).unwrap();
        assert_eq!((b["query"].as_str(), b["rating"].as_str()), (Some("q1"), Some("down")));
        assert_eq!(b["earlier"].as_array().unwrap().len(), 1, "only the turns before the rated one");
        assert!(rate(&mut thread, Some(live), 4, true, 7002).is_none(), "no block past the card's turn");
        assert!(rate(&mut thread, None, 3, true, 7002).is_none(), "no line while the card has no reply");
        std::fs::remove_dir_all(&dir).unwrap();
        println!("each click appends one full line with the earlier turns in order: ok");
    }

    /// AC-005: "a failed save logs one line and leaves the file alone"
    #[test]
    fn a_failed_save_logs_one_line_and_leaves_the_file_alone() {
        let dir = temp_dir("fail");
        let missing = dir.join("no-such-folder").join(FILE_NAME);
        let err = append(&missing, "{\"v\":1}").unwrap_err();
        assert!(!err.contains('\n') && err.contains("not saved"), "one log line: {err}");
        assert!(!missing.exists(), "no folder is made");
        let path = dir.join(FILE_NAME);
        std::fs::write(&path, "{\"old\":1}\n{\"old\":2}\n").unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o444)).unwrap();
        let err = append(&path, "{\"v\":1}").unwrap_err();
        assert!(!err.contains('\n'), "one log line: {err}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{\"old\":1}\n{\"old\":2}\n", "the file is untouched");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        save_logged(&dir, "{\"new\":3}");
        save_logged(&dir.join("gone"), "{\"new\":4}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{\"old\":1}\n{\"old\":2}\n{\"new\":3}\n", "earlier lines stay");
        std::fs::remove_dir_all(&dir).unwrap();
        println!("a failed save logs one line and leaves the file alone: ok");
    }

    /// AC-006: "the same reply keeps its id across clicks"
    #[test]
    fn the_same_reply_keeps_its_id_across_clicks() {
        let mut ids = ReplyIds::default();
        let got: Vec<String> = [1000, 1000, 1000, 1001, 999].iter().map(|&ms| ids.next(ms)).collect();
        assert_eq!(got, ["1000", "1000-2", "1000-3", "1001", "1001-2"]);
        let (mut thread, live) = thread_of_four();
        let id_of = |l: String| serde_json::from_str::<Value>(&l).unwrap()["reply_id"].as_str().unwrap().to_string();
        let first: Vec<String> = (0..3).map(|k| id_of(rate(&mut thread, Some(live.clone()), 3, k != 1, 9000 + k).unwrap())).collect();
        assert_eq!(first, ["2000", "2000", "2000"], "one id for every click on the card's reply");
        thread.archive(live.clone());
        thread.land(2000);
        assert_eq!(thread.live.id, "2000-2", "a reply in the same millisecond gets its own id");
        assert_eq!(id_of(rate(&mut thread, Some(live.clone()), 3, true, 9100).unwrap()), "2000", "the archived reply keeps its id");
        let back = thread.unarchive().unwrap();
        assert_eq!((thread.live.id.as_str(), back.query.as_str()), ("2000", "q3"), "a dropped follow-up brings the reply's id back");
        let all: Vec<&str> = thread.turns.iter().map(|t| t.rated.id.as_str()).collect();
        assert_eq!(all, ["1000", "1001", "1002"]);
        thread.clear();
        assert_eq!(thread.live, Rated::default());
        thread.land(1500);
        assert_eq!(thread.live.id, "2000-3", "ids never repeat, even on a new card");
        println!("the same reply keeps its id across clicks: ok");
    }
}
