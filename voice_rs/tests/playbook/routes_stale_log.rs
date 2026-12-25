//! Learned routes through the seal gate, which entries are served, the decision log row of every
//! reply turn, and how often the playbook file is read.

use std::collections::BTreeMap;
use std::path::Path;

use leko_core::models::Seal;
use leko_core::spec_lock;
use leko_voice::playbook::entry::{parse_book, Status};
use leko_voice::playbook::file_store::counts;
use leko_voice::playbook::turn_log::read_row;

use crate::book_setup::{youtube, Setup};
use crate::scripted_thread::{config_root, serial};

const NOW: &str = "2026-12-10T15:42:00Z";
const COUNTDOWN: Seal = Seal::CountdownSeal { wait_seconds: 600, unseal_requested_at: None };

/// An entry in file form with a status and the hashes it was learned under.
fn entry(id: &str, pattern: &str, status: &str, hashes: &BTreeMap<String, String>) -> String {
    let stored: Vec<String> = hashes.iter().map(|(part, hash)| format!("{part} = {hash:?}")).collect();
    format!("[[entry]]\nid = {id:?}\nstatus = {status:?}\npatterns = [{pattern:?}]\ntemplates = [\"It's {{local_day}}.\"]\nhashes = {{ {} }}\n\n", stored.join(", "))
}

/// "a learned route on a sealed rule is still refused"
pub(crate) fn a_learned_route_on_a_sealed_rule_is_still_refused() {
    let _lock = serial();
    let want = "Block YouTube has a countdown seal, so it stays on. Say start unlock for Block YouTube, then wait 10 minutes.";
    let mut spoken = Setup::with(vec![youtube(COUNTDOWN)]);
    assert_eq!(spoken.say("Turn off YouTube."), want);

    // The route carries a label, a sub label and a sentence; anything more in the file is ignored.
    let route = "[[entry]]\nid = \"route.off\"\npatterns = [\"switch off the video site\"]\n[entry.route]\nlabel = \"change_state\"\nsub_label = \"\"\nsentence = \"Turn off YouTube.\"\nenabled = false\nsave = true\n";
    let mut learned = Setup::with(vec![youtube(COUNTDOWN)]);
    learned.write_book(route);
    let before = std::fs::read(&learned.thread.rules).unwrap();
    assert_eq!(learned.say("switch off the video site"), want, "the same refusal as the spoken sentence");
    assert_eq!(learned.calls(), 0, "the router was not asked");
    assert_eq!(std::fs::read(&learned.thread.rules).unwrap(), before, "the sealed rule is left as it was");
    assert!(learned.thread.saved()[0].enabled);
    assert_eq!(learned.rows()[0].playbook_id, "route.off");

    // An unsealed rule is turned off by the learned route exactly as a spoken one turns it off.
    let mut open = Setup::with(vec![youtube(Seal::NoSeal)]);
    open.write_book(route);
    open.say("switch off the video site");
    assert!(!open.thread.saved()[0].enabled);

    // No playbook code saves rules: the only writes there are the playbook file and the log.
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/playbook");
    let mut files = vec![src.join("mod.rs")];
    files.extend(std::fs::read_dir(&src).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "rs")));
    for file in files.iter().filter(|f| !f.ends_with("file_store.rs")) {
        let text = std::fs::read_to_string(file).unwrap();
        for banned in ["atomic::save", "NativeStore", "fs::write", "pass_state::save", "seal_gate"] {
            assert!(!text.contains(banned), "{} calls {banned}", file.display());
        }
    }}

/// "only live entries are served and a changed part makes only its entries stale"
pub(crate) fn only_live_entries_are_served_and_a_changed_part_makes_only_its_entries_stale() {
    let _lock = serial();
    let mut setup = Setup::open();
    setup.at(NOW);
    let policy = spec_lock::compiled().hashes.clone();
    let mut changed = policy.clone();
    changed.insert("terms".to_string(), "a-hash-from-an-older-glossary".to_string());
    let only_other = BTreeMap::from([("ladder".to_string(), policy["ladder"].clone())]);
    let none = BTreeMap::new();
    let book = [
        entry("live.fresh", "ask the fresh day", "live", &policy),
        entry("live.part", "ask the part day", "live", &only_other),
        entry("live.bare", "ask the bare day", "live", &none),
        entry("live.old", "ask the old day", "live", &changed),
        entry("is.pending", "ask the pending day", "pending", &policy),
        entry("is.rejected", "ask the rejected day", "rejected", &policy),
        entry("is.stale", "ask the stale day", "stale", &policy),
    ]
    .concat();
    setup.write_book(&book);

    for served in ["fresh", "part", "bare"] {
        assert_eq!(setup.say(&format!("ask the {served} day")), "It's Thursday.", "{served}");
    }
    assert_eq!(setup.calls(), 0);
    for refused in ["old", "pending", "rejected", "stale"] {
        let before = setup.calls();
        setup.say(&format!("ask the {refused} day"));
        assert!(setup.calls() > before, "{refused} is not served");
    }

    // Only the entry whose stored part hash differs became stale; the rest keep their status.
    let saved = parse_book(&setup.book_text(), &[]).unwrap();
    let status: BTreeMap<String, Status> = saved.entries().map(|e| (e.id.clone(), e.status)).collect();
    assert_eq!(status["live.old"], Status::Stale);
    for id in ["live.fresh", "live.part", "live.bare"] {
        assert_eq!(status[id], Status::Live, "{id}");
    }
    assert_eq!((status["is.pending"], status["is.rejected"], status["is.stale"]), (Status::Pending, Status::Rejected, Status::Stale));}

/// "every reply writes a log row with a turn id and old rows still read"
pub(crate) fn every_reply_writes_a_log_row_with_a_turn_id_and_old_rows_still_read() {
    let _lock = serial();
    let mut setup = Setup::open();
    setup.at(NOW);
    let old = r#"{"engine":"glide","utterance":"old words","outcome":"inspect_state","path":"p"}"#;
    let newer = r#"{"v":2,"ts_ms":5,"turn_id":41,"spec_version":"2026.11.0","playbook_id":"x","outcome":"change_state"}"#;
    std::fs::write(&setup.log, format!("{old}\n{newer}\n")).unwrap();

    // Old rows still read, with the new keys empty.
    let row = read_row(old).expect("an old row reads");
    assert_eq!((row.v, row.ts_ms, row.turn_id, row.spec_version.as_str(), row.playbook_id.as_str()), (1, 0, 0, "", ""));
    assert_eq!(row.outcome, "inspect_state");

    let turns = ["hello", "thank you", "what time is it", "what rules do I have"];
    for said in turns {
        setup.say(said);
    }
    let rows = setup.rows();
    assert_eq!(rows.len(), 2 + turns.len(), "one row per reply turn, old rows kept");
    let new_rows = &rows[2..];
    let now_ms = leko_core::Moment::parse(NOW, "UTC".parse().unwrap()).unwrap().utc.timestamp_millis();
    for (offset, row) in new_rows.iter().enumerate() {
        assert_eq!(row.v, 2);
        assert_eq!(row.ts_ms, now_ms);
        assert_eq!(row.turn_id, 42 + offset as u64, "the numbering goes on after the last row in the file");
        assert_eq!(row.spec_version, "2026.12.25");
    }
    assert_eq!(new_rows[2].playbook_id, "seed.what_time");
    assert!(new_rows[0].playbook_id.is_empty() && new_rows[3].playbook_id.is_empty());
    let raw: Vec<serde_json::Value> = std::fs::read_to_string(&setup.log).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(raw[2]["path"], "before_router", "a canned greeting writes a row too");
    assert_eq!(raw[4]["path"], "playbook");
    assert_eq!(raw[5]["engine"], "glide", "a routed turn keeps the router's own fields");}

/// "an unchanged playbook is not re-read and tests write only to their temp folder"
pub(crate) fn an_unchanged_playbook_is_not_re_read_and_tests_write_only_to_their_temp_folder() {
    let _lock = serial();
    let mut setup = Setup::open();
    setup.at(NOW);
    let policy = spec_lock::compiled().hashes.clone();
    setup.write_book(&entry("reread", "ask the day again", "live", &policy));
    for _ in 0..6 {
        assert_eq!(setup.say("ask the day again"), "It's Thursday.");
    }
    assert_eq!(counts(&setup.book).0, 1, "six turns, one read");
    let reads = counts(&setup.book).0;
    for _ in 0..4 {
        setup.say("what day is it");
    }
    assert_eq!(counts(&setup.book).0, reads, "an unchanged file is read 0 more times");

    // A changed file is read once more.
    setup.write_book(&entry("reread", "ask the day once more", "live", &policy));
    assert_eq!(setup.say("ask the day once more"), "It's Thursday.");
    assert_eq!(counts(&setup.book).0, reads + 1);

    // Every path the turns wrote is inside the temporary folder, and nothing stray is left.
    for path in [&setup.support, &setup.log, &setup.book, &setup.thread.rules] {
        assert!(path.starts_with(config_root()), "{} is outside the temp folder", path.display());
    }
    let mut names: Vec<String> = std::fs::read_dir(&setup.support).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    assert_eq!(names, ["decision_log.jsonl", "learned_playbook.toml"]);}
