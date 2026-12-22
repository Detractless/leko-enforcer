//! The live dialogue file: created once, read on the next turn, and never allowed to break what
//! Maeve says.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use leko_voice::dialog::spec::{self, ensure_created, LiveSpec, DEFAULT_SOURCE};

use crate::scripted_thread::serial;

const CANCEL: &str = "cancel = [\n  \"Got it. No changes made.\",\n  \"Okay, cancelled. Nothing changed.\",\n  \"No problem. I left everything as it was.\",\n  \"Cancelled. Your rules are the same.\",\n]";
const COUNTDOWN: &str = r#"sealed_countdown = "Sealed {name} with a 10 minute countdown seal.""#;
const DEFAULT_COUNTDOWN: &str = "Sealed Block Reddit with a 10 minute countdown seal.";

/// `DEFAULT_SOURCE` with the first `from` swapped for `to`.
fn edited(from: &str, to: &str) -> String {
    assert!(DEFAULT_SOURCE.contains(from), "the default no longer holds `{from}`");
    DEFAULT_SOURCE.replacen(from, to, 1)
}

/// One live file in a temporary folder and the words read from it.
struct Rig {
    _dir: tempfile::TempDir,
    path: PathBuf,
    live: LiveSpec,
}

impl Rig {
    fn start(text: &str) -> Rig {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("maeve-dialogue.toml");
        std::fs::write(&path, text).unwrap();
        let live = LiveSpec::open(&path);
        Rig { _dir: dir, path, live }
    }

    /// Saves `text` and runs the per turn check. Returns whether the file was read again.
    fn save(&mut self, text: &str) -> bool {
        std::thread::sleep(Duration::from_millis(20));
        std::fs::write(&self.path, text).unwrap();
        self.live.refresh()
    }

    /// The first line of the cancel reply (the one line it has once a file words it as one).
    fn cancel(&self) -> String {
        self.live.spec().texts["general.cancel"].clone()
    }

    fn countdown(&self) -> String {
        spec::say_in(&self.live.spec(), "seal.sealed_countdown", &[("name", "Block Reddit")])
    }

    /// The log lines a save added, after the ones already there.
    fn new_log(&self, before: usize) -> Vec<String> {
        self.live.log[before..].to_vec()
    }
}

/// One log line that names the file, a line number and the problem.
fn assert_one_line(rig: &Rig, before: usize, problem: &str) {
    let lines = rig.new_log(before);
    assert_eq!(lines.len(), 1, "{lines:?}");
    let name = rig.path.display().to_string();
    let rest = lines[0].strip_prefix(&format!("{name}:")).unwrap_or_else(|| panic!("no file name in `{}`", lines[0]));
    let (number, why) = rest.split_once(": ").expect("a line number then the problem");
    assert!(number.parse::<usize>().is_ok_and(|n| n >= 1), "line number `{number}`");
    assert!(why.contains(problem), "`{why}` does not mention `{problem}`");
}

/// No sentence of the words in use shows a raw `{placeholder}` once its slots are filled.
fn assert_no_raw_placeholder(rig: &Rig) {
    let words = rig.live.spec();
    for (key, text) in &words.texts {
        let owned: Vec<(String, String)> = spec::placeholders(text).into_iter().map(|p| (p, "x".to_string())).collect();
        let slots: Vec<(&str, &str)> = owned.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        let spoken = spec::say_in(&words, key, &slots);
        assert!(!spoken.contains('{') && !spoken.contains('}'), "{key} speaks a raw placeholder: {spoken}");
    }
}

/// AC-004: "a missing live file is created once and an existing one is never overwritten"
#[test]
fn a_missing_live_file_is_created_once_and_an_existing_one_is_never_overwritten() {
    let _lock = serial();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Leko/nested/maeve-dialogue.toml");
    assert_eq!(ensure_created(&path, DEFAULT_SOURCE), Ok(true));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), DEFAULT_SOURCE);
    // The user edits it; the next start leaves it alone.
    let mine = format!("# my words\n{}", edited(CANCEL, r#"cancel = "Fine, nothing changed.""#));
    std::fs::write(&path, &mine).unwrap();
    assert_eq!(ensure_created(&path, DEFAULT_SOURCE), Ok(false));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), mine, "an existing file is never overwritten");
    // An empty file the user made is also theirs.
    std::fs::write(&path, "").unwrap();
    assert_eq!(ensure_created(&path, DEFAULT_SOURCE), Ok(false));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "");

    // Eight starts at once make the file exactly once.
    let racing = dir.path().join("race/maeve-dialogue.toml");
    let made: usize = (0..8)
        .map(|_| {
            let racing = racing.clone();
            std::thread::spawn(move || ensure_created(&racing, DEFAULT_SOURCE).unwrap())
        })
        .collect::<Vec<_>>()
        .into_iter()
        .map(|handle| usize::from(handle.join().unwrap()))
        .sum();
    assert_eq!(made, 1, "one start made the file");
    assert_eq!(std::fs::read_to_string(&racing).unwrap(), DEFAULT_SOURCE);

    // App start uses LEKO_DIALOGUE_FILE and attaches what it finds.
    let live = dir.path().join("start/maeve-dialogue.toml");
    std::env::set_var("LEKO_DIALOGUE_FILE", &live);
    spec::start_live();
    spec::detach();
    std::env::remove_var("LEKO_DIALOGUE_FILE");
    assert_eq!(std::fs::read_to_string(&live).unwrap(), DEFAULT_SOURCE);
    println!("a missing live file is created once and an existing one is never overwritten: ok");
}

/// AC-005: "an edit is used on the next turn and the unchanged check stays under 1 ms"
#[test]
fn an_edit_is_used_on_the_next_turn_and_the_unchanged_check_stays_under_1_ms() {
    let _lock = serial();
    let mut rig = Rig::start(DEFAULT_SOURCE);
    assert_eq!(rig.cancel(), "Got it. No changes made.");
    assert!(!rig.live.refresh(), "an untouched file is not read again");

    let mut checks: Vec<Duration> = (0..1000)
        .map(|_| {
            let start = Instant::now();
            let changed = rig.live.refresh();
            let took = start.elapsed();
            assert!(!changed);
            took
        })
        .collect();
    checks.sort();
    let median = checks[500];
    assert!(median <= Duration::from_millis(1), "median unchanged check {median:?}");

    let text = edited(CANCEL, r#"cancel = "Okay, I changed nothing.""#);
    std::thread::sleep(Duration::from_millis(20));
    std::fs::write(&rig.path, &text).unwrap();
    let start = Instant::now();
    assert!(rig.live.refresh(), "the edit is read on the next check");
    let reparse = start.elapsed();
    assert!(reparse <= Duration::from_millis(10), "changed file re-parse {reparse:?}");
    assert_eq!(rig.cancel(), "Okay, I changed nothing.");
    println!("median of 1000 unchanged checks: {median:?}, changed file re-parse: {reparse:?}");
    println!("an edit is used on the next turn and the unchanged check stays under 1 ms: ok");
}

/// AC-006: "a broken or half saved file keeps the last good words"
#[test]
fn a_broken_or_half_saved_file_keeps_the_last_good_words() {
    let _lock = serial();
    let good = edited(CANCEL, r#"cancel = "Okay, I changed nothing.""#);
    let mut rig = Rig::start(&good);
    assert_eq!(rig.cancel(), "Okay, I changed nothing.");
    let words = rig.live.spec();

    // A syntax error.
    let before = rig.live.log.len();
    assert!(rig.save(&format!("{good}\n[broken\n")));
    assert_one_line(&rig, before, "last good words stay");
    assert_eq!(*rig.live.spec(), *words);

    // A half saved file, cut in the middle of a quoted sentence.
    let cut = good.find("Okay, I changed").unwrap() + 8;
    let before = rig.live.log.len();
    assert!(rig.save(&good[..cut]));
    assert_one_line(&rig, before, "last good words stay");
    assert_eq!(*rig.live.spec(), *words);

    // An unknown key is ignored and the rest of the file still applies.
    let before = rig.live.log.len();
    let unknown = good.replacen("greeting =", "bogus_key = \"hi\"\ngreeting =", 1);
    assert!(rig.save(&unknown.replacen(CANCEL, r#"cancel = "Second edit.""#, 1).replacen("Okay, I changed nothing.", "Second edit.", 1)));
    assert_one_line(&rig, before, "is not known, so it is ignored");
    assert_eq!(rig.cancel(), "Second edit.");

    // A bad or missing placeholder keeps the words in use for that key only.
    assert!(rig.save(&good.replacen(COUNTDOWN, r#"sealed_countdown = "Sealed {name} for ten minutes.""#, 1)));
    assert_eq!(rig.countdown(), "Sealed Block Reddit for ten minutes.");
    for bad in [r#"sealed_countdown = "Sealed {nme} soon.""#, r#"sealed_countdown = "Sealed it soon.""#] {
        let before = rig.live.log.len();
        assert!(rig.save(&good.replacen(COUNTDOWN, bad, 1)));
        assert_one_line(&rig, before, "seal.sealed_countdown");
        assert_eq!(rig.countdown(), "Sealed Block Reddit for ten minutes.", "the last good words of that key stay");
        assert_eq!(rig.cancel(), "Okay, I changed nothing.", "the rest of the file applies");
        assert_no_raw_placeholder(&rig);
    }

    // A next that names no node, a next that loops back, and an option key nobody knows.
    let node_before = rig.live.spec().nodes["ask_target_kind"].clone();
    let loops = DEFAULT_SOURCE.replacen("id = \"type_sites\"\nlabel = \"Type websites…\"\nmode = \"type\"\nnext = \"ask_schedule\"", "id = \"type_sites\"\nlabel = \"Type websites…\"\nmode = \"type\"\nnext = \"pick_site\"", 1);
    assert_ne!(loops, DEFAULT_SOURCE);
    let cases = [
        ("ask_target_kind", edited("next = \"ask_app_kind\"", "next = \"nowhere\"")),
        ("pick_site", loops),
        ("ask_target_kind", edited("hears = [\"websites\", \"website\", \"a website\", \"site\", \"sites\", \"a site\"]","hears = [\"websites\"]\naction = \"open_browser\"")),
    ];
    for (node, text) in cases {
        let before = rig.live.log.len();
        assert!(rig.save(&text));
        assert_one_line(&rig, before, &format!("node {node}"));
        assert_eq!(rig.live.spec().nodes["ask_target_kind"], node_before, "{node} keeps its last good options");
        assert_no_raw_placeholder(&rig);
    }

    // The file is deleted while Maeve runs: the words stay and nothing is logged.
    assert!(rig.save(&good));
    let before = rig.live.log.len();
    std::fs::remove_file(&rig.path).unwrap();
    assert!(!rig.live.refresh());
    assert_eq!(rig.cancel(), "Okay, I changed nothing.");
    assert!(rig.new_log(before).is_empty());

    // An empty save keeps the words; the full save after it is used.
    let before = rig.live.log.len();
    assert!(rig.save(""));
    assert_one_line(&rig, before, "holds no words");
    assert_eq!(rig.cancel(), "Okay, I changed nothing.");
    assert!(rig.save(&edited(CANCEL, r#"cancel = "Back again.""#)));
    assert_eq!(rig.cancel(), "Back again.");
    assert_no_raw_placeholder(&rig);
    println!("a broken or half saved file keeps the last good words: ok");
}

/// AC-007: "a live file from an older build still loads and gains new keys from the default"
#[test]
fn a_live_file_from_an_older_build_still_loads_and_gains_new_keys_from_the_default() {
    let _lock = serial();
    let older = "[general]\ncancel = \"Old words, nothing changed.\"\n\n[retired]\nold_key = \"gone in this build\"\n\n";
    let rig = Rig::start(older);
    assert_eq!(rig.cancel(), "Old words, nothing changed.", "the file's own words are used");
    assert_eq!(rig.countdown(), DEFAULT_COUNTDOWN, "a key the file lacks takes the default");
    let words = rig.live.spec();
    let default = spec::default_spec();
    assert_eq!(words.texts.len(), default.texts.len(), "every default key is present");
    assert_eq!(words.nodes.len(), default.nodes.len(), "every default node is present");
    assert_eq!(words.nodes["pick_site"], default.nodes["pick_site"]);
    assert_eq!(words.nodes["ask_target_kind"].options.len(), 3, "a question the file lacks takes the default");
    assert_eq!(rig.live.log.len(), 1, "{:?}", rig.live.log);
    assert!(rig.live.log[0].contains("`retired.old_key` is not known, so it is ignored"), "{:?}", rig.live.log);
    println!("a live file from an older build still loads and gains new keys from the default: ok");
}

/// "an unedited copy never hides a newer build's words and an edit still wins" (2026-12-22: the
/// copy made on a first start had frozen every line, so new wording never reached the app).
#[test]
fn an_unedited_copy_never_hides_a_newer_builds_words_and_an_edit_still_wins() {
    let _lock = serial();
    let countdown = |live: &LiveSpec| spec::say_in(&live.spec(), "seal.sealed_countdown", &[("name", "Block Reddit")]);
    // An older build's words: one line worded the old way and one key this build no longer has.
    let old = format!("{}\n[retired]\nold_key = \"gone in this build\"\n", edited(COUNTDOWN, r#"sealed_countdown = "Old words for {name}.""#));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("maeve-dialogue.toml");
    let base = spec::base_path(&path);
    std::fs::write(&path, &old).unwrap();

    // No base file (a file from before base files): nothing is guessed, every line still wins.
    assert_eq!(spec::renew_unedited(&path, DEFAULT_SOURCE, "2026-12-22"), Ok(None));
    assert!(!base.exists());
    assert_eq!(countdown(&LiveSpec::open(&path)), "Old words for Block Reddit.");

    // With its base, a line nobody edited takes this build's words and nothing is logged for it.
    std::fs::write(&base, &old).unwrap();
    let live = LiveSpec::open(&path);
    assert_eq!(countdown(&live), DEFAULT_COUNTDOWN);
    assert!(live.log.is_empty(), "{:?}", live.log);

    // An edited line still wins, the others follow the build, and the edited file is left alone.
    let mine = old.replacen(CANCEL, r#"cancel = "Fine, nothing changed.""#, 1);
    std::fs::write(&path, &mine).unwrap();
    assert_eq!(spec::renew_unedited(&path, DEFAULT_SOURCE, "2026-12-22"), Ok(None));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), mine);
    let live = LiveSpec::open(&path);
    assert_eq!(live.spec().texts["general.cancel"], "Fine, nothing changed.");
    assert_eq!(countdown(&live), DEFAULT_COUNTDOWN);

    // Unedited: a start renews the file and its base, and keeps a dated copy beside a copy
    // that is already there, which is never written over.
    std::fs::write(&path, &old).unwrap();
    let taken = dir.path().join("maeve-dialogue.toml.2026-12-22.bak");
    std::fs::write(&taken, "an earlier copy").unwrap();
    let copy = spec::renew_unedited(&path, DEFAULT_SOURCE, "2026-12-22").unwrap().expect("the file is renewed");
    assert_eq!(copy, dir.path().join("maeve-dialogue.toml.2026-12-22.2.bak"));
    assert_eq!(std::fs::read_to_string(&copy).unwrap(), old);
    assert_eq!(std::fs::read_to_string(&taken).unwrap(), "an earlier copy");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), DEFAULT_SOURCE);
    assert_eq!(std::fs::read_to_string(&base).unwrap(), DEFAULT_SOURCE);
    assert_eq!(spec::renew_unedited(&path, DEFAULT_SOURCE, "2026-12-22"), Ok(None), "the next start has nothing to do");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 4, "the file, its base and two copies");
    println!("an unedited copy never hides a newer build's words and an edit still wins: ok");
}

/// AC-006: "a live file from before lists still loads and a bad list is ignored"
#[test]
fn a_live_file_from_before_lists_still_loads_and_a_bad_list_is_ignored() {
    let _lock = serial();
    let default = spec::default_spec();

    // A file written before lists: one line for two variety keys.
    let mut rig = Rig::start("[general]\ngreeting = \"My own hello.\"\nunsupported = \"Not something I do.\"\n");
    let words = rig.live.spec();
    assert_eq!(words.texts["general.greeting"], "My own hello.", "the user's own line is used");
    assert!(!words.lists.contains_key("general.greeting"), "a one line override replaces the whole list");
    assert!(!words.lists.contains_key("general.unsupported"), "so does a second one");
    for _ in 0..3 {
        assert_eq!(spec::say_in(&words, "general.greeting", &[]), "My own hello.", "that key now has one line");
    }
    assert_eq!(words.lists["general.ack"], default.lists["general.ack"], "a variety key the file lacks keeps the built-in list");
    assert!(rig.live.log.is_empty(), "nothing in an old file is a problem: {:?}", rig.live.log);

    // A list with a placeholder the built-in lines do not have is ignored, the built-in list stays.
    let before = rig.live.log.len();
    assert!(rig.save("[general]\ncancel = [\"Cancelled {name}.\", \"Stopped.\"]\ngreeting = \"My own hello.\"\n"));
    let words = rig.live.spec();
    assert_eq!(words.lists["general.cancel"], default.lists["general.cancel"], "the built-in list is kept");
    assert_eq!(words.texts["general.cancel"], default.texts["general.cancel"]);
    assert!(rig.new_log(before).iter().any(|line| line.contains("general.cancel") && line.contains("placeholders")), "{:?}", rig.new_log(before));
    assert_eq!(words.texts["general.greeting"], "My own hello.", "the rest of the file applies");

    // A list a user writes with right placeholders is taken, and a list of 6 lines is not.
    assert!(rig.save("[general]\ncancel = [\"One.\", \"Two.\"]\n"));
    assert_eq!(rig.live.spec().lists["general.cancel"], ["One.", "Two."]);
    let before = rig.live.log.len();
    assert!(rig.save("[general]\ncancel = [\"1.\", \"2.\", \"3.\", \"4.\", \"5.\", \"6.\"]\ngreeting = \"My own hello.\"\n"));
    assert_eq!(rig.live.spec().lists["general.cancel"], default.lists["general.cancel"], "a bad list is ignored");
    assert!(!rig.new_log(before).is_empty(), "the bad list is logged");

    // A broken file keeps the last good words.
    assert!(rig.save("[general]\ncancel = [\"One.\", \"Two.\"]\n"));
    let good = rig.live.spec();
    assert!(rig.save("[general\ncancel = ["));
    assert_eq!(rig.live.spec().lists, good.lists, "a broken file keeps the last good lists");
    assert_eq!(rig.live.spec().texts, good.texts, "and the last good words");
    println!("a live file from before lists still loads and a bad list is ignored: ok");
}
