//! The Browse models page's search box and what it knows: the typed words, the answer on screen
//! and which run of the helper the answer belongs to. Typing waits for a pause before a search
//! starts; every start gets a run number and only the newest run may change the page, so an old
//! answer never replaces a newer one. Plain state with no drawing and no network.

use super::search_box::one_line;
use crate::native::settings_pages::add_model::form::local_forms::parse_repo;
use crate::native::settings_pages::one_model::info_lines::date_text;
use serde_json::Value;

/// How long (ms) the box must rest before a search starts.
pub const PAUSE_MS: f64 = 400.0;
/// The most a person can type or paste into the box.
const MAX_TEXT: usize = 200;

/// What the page shows under the box.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase { #[default] Loading, Ready, Empty, Offline, Busy, NotStarted, BadAnswer }

/// A model of the list: its repo, its name, its maker, who made the file, its size words, and
/// whether it is too big, has no room on the disk, comes in parts, needs a login or was tried by Leko.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit { pub repo: String, pub name: String, pub maker: String, pub author: String, pub size: String, pub too_big: bool, pub no_room: bool, pub parts: bool, pub gated: bool, pub tested: bool, pub since: String }

impl Hit {
    /// The words at the right of the row: one true word for what stops it, else its size.
    pub fn size_label(&self) -> String {
        if self.too_big { "Too big" } else if self.no_room { "No room" } else if self.parts { "In parts" } else { return self.size.replacen("about ", "~", 1) }.to_string()
    }

    /// The upload date as "Apr 29, 2025"; nothing when the list gave none.
    pub fn date_label(&self) -> String {
        let long = date_text(&self.since);
        if long == self.since { return String::new(); }
        let (month, rest) = long.split_once(' ').unwrap_or(("", ""));
        format!("{} {rest}", month.get(..3).unwrap_or(month))
    }

    /// The second line: the maker, and "file by ..." when the file is by someone else, so two of one name differ.
    pub fn by_line(&self) -> String {
        let by = if !self.author.is_empty() && !self.author.eq_ignore_ascii_case(&self.maker) { format!("file by {}", self.author) } else { String::new() };
        match (self.maker.is_empty(), by.is_empty()) { (false, false) => format!("{}, {by}", self.maker), (false, true) => self.maker.clone(), (true, false) => by, _ => String::new() }
    }
}

/// What a search asks of the helper: the popular list, some words, or one exact model.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Query { Popular, Search(String), Exact(String) }

/// What an answer did to the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Got { Old, Shown, Found }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Browse {
    pub text: String,
    pub phase: Phase,
    pub hits: Vec<Hit>,
    /// A real text box is open over the field (it draws the words and the hint), and it has the cursor.
    pub boxed: bool,
    pub lit: bool,
    /// The words the box held at the last look, so a change in the box is told from a change by the page.
    pub shown: String,
    /// When (ms) the box last changed, whether a search is waiting for the pause, the run the page waits on and what it asked.
    typed_at: f64,
    dirty: bool,
    pub latest: u64,
    asked: Option<Query>,
}

impl Browse {
    /// The page opens: an empty box and the popular list asked for at once.
    pub fn open(now: f64) -> Browse { Browse { dirty: true, typed_at: now - PAUSE_MS, ..Default::default() } }

    fn changed(&mut self, now: f64) { (self.typed_at, self.dirty) = (now, true); }

    /// The page holds `n` made-up models and waits for no search (a late answer is old): for tests and the debug pill, which have no network.
    pub fn fill_made_up(&mut self, n: usize) {
        let hit = |k: usize| Hit { repo: format!("maker/model-{k}"), name: format!("Made up {k}"), maker: "Maker".into(), author: "Maker".into(), size: "about 2 GB".into(), too_big: false, no_room: false, parts: false, gated: false, tested: false, since: String::new() };
        (self.hits, self.phase, self.latest, self.dirty) = ((1..=n).map(hit).collect(), if n == 0 { Phase::Empty } else { Phase::Ready }, u64::MAX, false);
    }

    /// Typed or pasted words go to the end of the box; control marks are dropped.
    pub fn type_text(&mut self, text: &str, now: f64) {
        let room = MAX_TEXT.saturating_sub(self.text.chars().count());
        self.text.extend(text.chars().filter(|c| !c.is_control()).take(room));
        self.changed(now);
    }

    /// The text box now holds `text` (already one line of at most 200 characters): the page takes
    /// it whole, and a search waits for the pause when it changed.
    pub fn set_words(&mut self, text: &str, now: f64) {
        if self.text != text { self.text = text.to_string(); self.changed(now); }
    }

    /// Called when the box may have changed or the page changed the words itself. What the box
    /// holds is cut to one line first. A change in the box goes to the page; a change by the page
    /// goes back as `Some(words)` for the box to show. A box that held too much is given its cut words too.
    pub fn reconcile(&mut self, in_box: &str, now: f64) -> Option<String> {
        let words = one_line(in_box);
        if words != self.shown {
            self.shown = words.clone();
            self.set_words(&words, now);
        } else if self.text != self.shown {
            self.shown = self.text.clone();
            return Some(self.text.clone());
        }
        (words != in_box).then_some(words)
    }

    pub fn backspace(&mut self, now: f64) { if self.text.pop().is_some() { self.changed(now); } }

    /// Return, or Try again: the search starts now, with no pause.
    pub fn search_now(&mut self, now: f64) { (self.typed_at, self.dirty, self.phase) = (now - PAUSE_MS, true, Phase::Loading); }

    /// What the box asks for: nothing typed is the popular list, a name or link is that one model.
    pub fn query(&self) -> Query {
        let text = self.text.trim();
        if text.is_empty() { Query::Popular } else if let Some(repo) = parse_repo(text) { Query::Exact(repo) } else { Query::Search(text.to_string()) }
    }

    /// The search to start, once the box has rested for the pause; it is asked for once.
    pub fn due(&mut self, now: f64) -> Option<Query> {
        if !self.dirty || now - self.typed_at < PAUSE_MS { return None; }
        self.dirty = false;
        Some(self.query())
    }

    /// The helper was started for `query` as run `run`; the page waits for that run alone.
    pub fn started(&mut self, run: u64, query: Query) { (self.latest, self.phase, self.asked) = (run, Phase::Loading, Some(query)); }

    /// A search is waiting for the pause or for its answer, so the page keeps being redrawn.
    pub fn pending(&self) -> bool { self.dirty || self.phase == Phase::Loading }

    /// An answer came for `run`. Only the newest run counts. A list shows its rows; an exact
    /// model is handed back to the caller to open; a failure says which way it failed.
    pub fn answer(&mut self, run: u64, ok: bool, why: &str, value: &Value) -> Got {
        if run != self.latest { return Got::Old; }
        if ok && matches!(self.asked, Some(Query::Exact(_))) {
            // The page behind the model's page shows what it showed before, or asks for the popular list.
            if self.hits.is_empty() { (self.text, self.dirty, self.typed_at) = (String::new(), true, f64::NEG_INFINITY); } else { self.phase = Phase::Ready; }
            return Got::Found;
        }
        let hits: Vec<Hit> = value["models"].as_array().map(|a| a.iter().filter_map(hit_of).collect()).unwrap_or_default();
        self.phase = match (ok, why) { (true, _) if hits.is_empty() => Phase::Empty, (true, _) => Phase::Ready, (false, "offline") => Phase::Offline, (false, "not_found") => Phase::Empty, (false, "not_started") => Phase::NotStarted, (false, "bad_answer") => Phase::BadAnswer, _ => Phase::Busy };
        self.hits = if ok { hits } else { Vec::new() };
        Got::Shown
    }
}

fn hit_of(v: &Value) -> Option<Hit> {
    let text = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let repo = text("repo");
    (!repo.is_empty()).then(|| Hit { name: if text("name").is_empty() { repo.clone() } else { text("name") }, maker: text("maker"), author: text("author"), size: text("size"), too_big: v["too_big"] == true, no_room: v["no_room"] == true, parts: v["parts"] == true, gated: v["gated"] == true, tested: v["tested"] == true, since: text("since"), repo })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn list(names: &[&str]) -> Value { json!({ "models": names.iter().map(|n| json!({ "repo": format!("a/{n}"), "name": n, "maker": "A", "size": "about 2.5 GB" })).collect::<Vec<_>>() }) }

    #[test]
    fn typing_waits_for_a_pause_and_an_old_answer_never_replaces_a_newer_one() {
        // The page opens on the popular list at once.
        let mut b = Browse::open(1000.0);
        assert_eq!(b.due(1000.0), Some(Query::Popular));
        assert_eq!(b.due(1001.0), None, "a search is asked for once");
        b.started(1, Query::Popular);
        // Typing waits: nothing starts while the letters keep coming, one search starts after the pause.
        b.type_text("q", 2000.0);
        b.type_text("w", 2100.0);
        assert_eq!((b.due(2200.0), b.due(2499.0)), (None, None), "the pause has not passed");
        assert_eq!(b.due(2500.0), Some(Query::Search("qw".into())));
        assert_eq!(b.due(2600.0), None);
        b.started(2, Query::Search("qw".into()));
        // More typing starts a newer search; the answer of the older run arrives late and changes nothing.
        b.type_text("en", 3000.0);
        let q = b.due(3400.0).unwrap();
        b.started(3, q);
        assert_eq!(b.answer(2, true, "", &list(&["Old"])), Got::Old);
        assert_eq!((b.phase, b.hits.len()), (Phase::Loading, 0), "the old answer left the page alone");
        assert_eq!(b.answer(3, true, "", &list(&["New", "Newer"])), Got::Shown);
        assert_eq!((b.phase, b.hits[0].name.as_str()), (Phase::Ready, "New"));
        assert_eq!(b.answer(2, true, "", &list(&["Older"])), Got::Old, "and it stays out after the newer one came");
        // A name or link is the exact way; an empty box again is the popular list again.
        b.type_text(" https://huggingface.co/a/B-GGUF", 4000.0);
        assert_eq!(b.query(), Query::Search("qwen https://huggingface.co/a/B-GGUF".into()), "words around a link are a search");
        b.text = "https://huggingface.co/a/B-GGUF".into();
        assert_eq!(b.query(), Query::Exact("a/B-GGUF".into()));
        b.text.clear();
        assert_eq!(b.query(), Query::Popular);
        b.type_text("x", 5000.0);
        b.backspace(5100.0);
        assert_eq!(b.due(5600.0), Some(Query::Popular));
        // A model too big says so in the list, and the box takes no control marks and no more than its room.
        let big = json!({ "models": [{ "repo": "a/Huge", "name": "Huge", "too_big": true, "size": "about 40 GB" }, { "repo": "a/Gated", "gated": true }] });
        b.started(9, Query::Popular);
        b.answer(9, true, "", &big);
        assert_eq!((b.hits[0].size_label().as_str(), b.hits[1].size_label().as_str(), b.hits[1].gated), ("Too big", "", true));
        let mut c = Browse::default();
        c.type_text(&format!("a\u{7}\n{}", "b".repeat(500)), 0.0);
        assert_eq!(c.text.chars().count(), 200);
        assert!(!c.text.chars().any(char::is_control));
        // Words that arrive whole from the text box wait for the same pause, and the same words start nothing.
        let mut d = Browse::open(0.0);
        d.due(0.0);
        d.set_words("qw", 10_000.0);
        assert_eq!((d.due(10_100.0), d.due(10_400.0)), (None, Some(Query::Search("qw".into()))));
        d.set_words("qw", 11_000.0);
        assert_eq!(d.due(12_000.0), None, "unchanged words ask for nothing");
        // The box and the page keep one set of words: a change in the box goes to the page, a change by the page goes back.
        let mut e = Browse::open(0.0);
        assert_eq!(e.reconcile("ab", 100.0), None);
        assert_eq!(e.text, "ab");
        assert_eq!(e.reconcile("ab\nsecond", 200.0), Some("ab".to_string()), "the page keeps its words and the box is given them cut to one line");
        e.text.clear();
        assert_eq!(e.reconcile("ab", 300.0), Some(String::new()), "the page emptied the words: the box is told");
        assert_eq!(e.reconcile("", 400.0), None);
    }

    #[test]
    fn a_found_model_leaves_the_list_ready_or_asks_for_the_popular_one_and_two_of_a_name_differ() {
        let mut b = Browse::open(0.0);
        b.due(0.0);
        b.started(1, Query::Popular);
        b.answer(1, true, "", &list(&["One"]));
        b.text = "https://huggingface.co/a/B-GGUF".into();
        b.started(2, Query::Exact("a/B-GGUF".into()));
        assert_eq!(b.answer(2, true, "", &json!({})), Got::Found);
        assert_eq!((b.phase, b.hits.len()), (Phase::Ready, 1), "back from the page shows the old hits");
        let mut e = Browse::open(0.0);
        e.due(0.0);
        e.text = "https://huggingface.co/a/B-GGUF".into();
        e.started(1, Query::Exact("a/B-GGUF".into()));
        assert_eq!(e.answer(1, true, "", &json!({})), Got::Found);
        assert_eq!((e.due(1.0), e.text.as_str()), (Some(Query::Popular), ""), "with no hits the popular list is asked for");
        let h = |maker: &str, author: &str| Hit { repo: "a/B".into(), name: "Qwen3 4B".into(), maker: maker.into(), author: author.into(), size: String::new(), too_big: false, no_room: false, parts: false, gated: false, tested: false, since: String::new() };
        assert_eq!((h("Qwen", "Qwen").by_line().as_str(), h("Qwen", "unsloth").by_line().as_str()), ("Qwen", "Qwen, file by unsloth"));
        for (why, phase) in [("not_started", Phase::NotStarted), ("bad_answer", Phase::BadAnswer), ("slow", Phase::Busy)] {
            let mut f = Browse::default();
            f.started(1, Query::Popular);
            f.answer(1, false, why, &json!({}));
            assert_eq!(f.phase, phase, "{why}");
        }
    }
}
