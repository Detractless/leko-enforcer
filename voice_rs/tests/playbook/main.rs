//! The learned playbook through the real turn path: the file tests live here, the hit tests in
//! `hits`, and the route, stale, log and read count tests in `routes_stale_log`. Each named test
//! prints its name when it passes.

#[path = "../dialogue_spec/scripted_thread.rs"]
#[allow(dead_code)]
mod scripted_thread;

mod book_setup;
mod hits;
mod open_question_first;
mod routes_stale_log;
mod turn_ids;

use leko_voice::playbook::entry::{parse_book, Item, Status};
use leko_voice::playbook::file_store::counts;

use book_setup::Setup;
use scripted_thread::serial;

const NOON_TIME: &str = "2026-12-10T15:42:00Z";

/// "a broken playbook is reported left untouched and the seed still answers"
#[test]
fn a_broken_playbook_is_reported_left_untouched_and_the_seed_still_answers() {
    let _lock = serial();
    let mut setup = Setup::open();
    setup.at(NOON_TIME);

    // A missing file is the seed alone, with nothing reported.
    assert_eq!(setup.say("What time is it?"), "It's 3:42 PM.");
    assert_eq!(counts(&setup.book), (0, 0, None));
    assert!(!setup.book.exists(), "a missing file is not created");

    // A broken file is reported once, however many turns follow, and stays byte for byte.
    let broken = "[[entry\nid = \"never closed\n";
    setup.write_book(broken);
    for _ in 0..3 {
        assert_eq!(setup.say("what time is it"), "It's 3:42 PM.", "the seed still answers");
    }
    let (_, reports, problem) = counts(&setup.book);
    assert_eq!(reports, 1, "reported once");
    assert!(problem.is_some_and(|text| !text.is_empty()), "the report names the problem");
    assert_eq!(setup.book_text(), broken, "the broken file is left byte for byte");

    // An empty file is reported once too, and left empty.
    setup.write_book("");
    for _ in 0..2 {
        assert_eq!(setup.say("what day is it"), "It's Thursday.");
    }
    let (_, reports, problem) = counts(&setup.book);
    assert_eq!(reports, 2, "the empty file is reported once more");
    assert!(problem.is_some_and(|text| text.contains("empty")));
    assert_eq!(setup.book_text(), "");
    assert_eq!(setup.calls(), 0, "the seed answered without the router");
    let names: Vec<String> = std::fs::read_dir(&setup.support).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert!(!names.iter().any(|name| name.ends_with(".tmp")), "no temp file was left: {names:?}");
    println!("a broken playbook is reported left untouched and the seed still answers: ok");
}

const OLDER_FILE: &str = r#"
[[entry]]
id = "old.day"
patterns = ["which day are we on"]
templates = ["It's {local_day}."]
mood = "cheerful"

[[entry]]
id = "old.changed"
patterns = ["what is the date called"]
templates = ["It's {local_day}."]
[entry.hashes]
terms = "an-older-hash"

[[entry]]
id = 7
patterns = "this entry does not read"
"#;

/// "an older playbook loads and unknown entries are kept"
#[test]
fn an_older_playbook_loads_and_unknown_entries_are_kept() {
    let _lock = serial();
    let mut setup = Setup::open();
    setup.at(NOON_TIME);
    setup.write_book(OLDER_FILE);

    // No `v`, no status and no hashes: the entry loads as live and answers.
    assert_eq!(setup.say("Which day are we on?"), "It's Thursday.");
    assert_eq!(setup.calls(), 0);
    // The entry with an older hash is stale now, so the router is asked for it.
    setup.say("what is the date called");
    assert!(setup.calls() > 0, "a stale entry is not served");

    // The file was saved, and everything it held is still there.
    let book = parse_book(&setup.book_text(), &[]).expect("the saved file reads");
    assert_eq!(book.items.len(), 3, "no entry was dropped");
    assert_eq!(book.items.iter().filter(|item| matches!(item, Item::Raw(_))).count(), 1, "the unreadable entry is kept as it was");
    let entries: Vec<_> = book.entries().collect();
    assert_eq!(entries[0].status, Status::Live);
    assert_eq!(entries[0].extra.get("mood").and_then(|v| v.as_str()), Some("cheerful"), "a field this program does not know is kept");
    assert_eq!(entries[1].status, Status::Stale);
    assert!(setup.book_text().contains("v = 2"), "the saved file carries the new shape version");
    println!("an older playbook loads and unknown entries are kept: ok");
}

/// "what time is it is answered from the seed and a near miss is not"
#[test]
fn what_time_is_it_is_answered_from_the_seed_and_a_near_miss_is_not() {
    hits::what_time_is_it_is_answered_from_the_seed_and_a_near_miss_is_not();
    println!("what time is it is answered from the seed and a near miss is not: ok");
}

/// "a hit skips the router and a waiting question is not hijacked"
#[test]
fn a_hit_skips_the_router_and_a_waiting_question_is_not_hijacked() {
    hits::a_hit_skips_the_router_and_a_waiting_question_is_not_hijacked();
    println!("a hit skips the router and a waiting question is not hijacked: ok");
}

/// "live values are filled on the turn and an unfillable entry is skipped"
#[test]
fn live_values_are_filled_on_the_turn_and_an_unfillable_entry_is_skipped() {
    hits::live_values_are_filled_on_the_turn_and_an_unfillable_entry_is_skipped();
    println!("live values are filled on the turn and an unfillable entry is skipped: ok");
}

/// "a reworded sentence meets the front readers again"
#[test]
fn a_reworded_sentence_meets_the_front_readers_again() {
    hits::a_reworded_sentence_meets_the_front_readers_again();
    println!("a reworded sentence meets the front readers again: ok");
}

/// "a bad template line is dropped and the others still rotate"
#[test]
fn a_bad_template_line_is_dropped_and_the_others_still_rotate() {
    hits::a_bad_template_line_is_dropped_and_the_others_still_rotate();
    println!("a bad template line is dropped and the others still rotate: ok");
}

/// "a learned route on a sealed rule is still refused"
#[test]
fn a_learned_route_on_a_sealed_rule_is_still_refused() {
    routes_stale_log::a_learned_route_on_a_sealed_rule_is_still_refused();
    println!("a learned route on a sealed rule is still refused: ok");
}

/// "only live entries are served and a changed part makes only its entries stale"
#[test]
fn only_live_entries_are_served_and_a_changed_part_makes_only_its_entries_stale() {
    routes_stale_log::only_live_entries_are_served_and_a_changed_part_makes_only_its_entries_stale();
    println!("only live entries are served and a changed part makes only its entries stale: ok");
}

/// "every reply writes a log row with a turn id and old rows still read"
#[test]
fn every_reply_writes_a_log_row_with_a_turn_id_and_old_rows_still_read() {
    routes_stale_log::every_reply_writes_a_log_row_with_a_turn_id_and_old_rows_still_read();
    println!("every reply writes a log row with a turn id and old rows still read: ok");
}

/// "an unchanged playbook is not re-read and tests write only to their temp folder"
#[test]
fn an_unchanged_playbook_is_not_re_read_and_tests_write_only_to_their_temp_folder() {
    routes_stale_log::an_unchanged_playbook_is_not_re_read_and_tests_write_only_to_their_temp_folder();
    println!("an unchanged playbook is not re-read and tests write only to their temp folder: ok");
}
