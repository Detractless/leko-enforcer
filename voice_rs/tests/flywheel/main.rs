//! The flywheel through the real turn path, with the fake CLI of the live Teacher tests. The work
//! lives in the sibling files; each named test here holds its quoted name and prints it when it
//! passes. Tests run one at a time because they share the process environment.

#[path = "../dialogue_spec/scripted_thread.rs"]
#[allow(dead_code)]
mod scripted_thread;
#[path = "../live_teacher/harness.rs"]
#[allow(dead_code)]
mod harness;

mod file_tests;
mod grader_tests;
mod layout_tests;
mod learn_tests;
#[path = "../lock_reach/mod.rs"]
mod lock_reach;
mod rating_notes;
mod rating_tests;

use scripted_thread::serial;

/// "a note row for a seen turn reaches the queue"
#[test]
fn a_note_row_for_a_seen_turn_reaches_the_queue() {
    let _lock = serial();
    rating_notes::note_row_for_a_seen_turn_reaches_the_queue();
    println!("a note row for a seen turn reaches the queue: ok");
}

/// "the grader prompt holds the note the earlier turns and the open question"
#[test]
fn the_grader_prompt_holds_the_note_the_earlier_turns_and_the_open_question() {
    let _lock = serial();
    rating_notes::grader_prompt_holds_the_note_the_earlier_turns_and_the_open_question();
    println!("the grader prompt holds the note the earlier turns and the open question: ok");
}

/// "a skip verdict writes no playbook entry"
#[test]
fn a_skip_verdict_writes_no_playbook_entry() {
    let _lock = serial();
    grader_tests::skip_verdict_writes_no_playbook_entry();
    println!("a skip verdict writes no playbook entry: ok");
}

/// "a graded thumbs down is saved pending and never answers"
#[test]
fn a_graded_thumbs_down_is_saved_pending_and_never_answers() {
    let _lock = serial();
    grader_tests::graded_thumbs_down_is_saved_pending_and_never_answers();
    println!("a graded thumbs down is saved pending and never answers: ok");
}

/// "a thumbs down on a learned reply still rejects it at once"
#[test]
fn a_thumbs_down_on_a_learned_reply_still_rejects_it_at_once() {
    let _lock = serial();
    rating_tests::thumbs_down_on_a_learned_reply_still_rejects_it_at_once();
    println!("a thumbs down on a learned reply still rejects it at once: ok");
}

/// "a good teacher reply goes live and the next time needs no cli call"
#[test]
fn a_good_teacher_reply_goes_live_and_the_next_time_needs_no_cli_call() {
    let _lock = serial();
    learn_tests::good_reply_goes_live_and_next_time_needs_no_cli_call();
    println!("a good teacher reply goes live and the next time needs no cli call: ok");
}

/// "a pattern that would swallow yes or an option label is refused"
#[test]
fn a_pattern_that_would_swallow_yes_or_an_option_label_is_refused() {
    let _lock = serial();
    learn_tests::a_pattern_that_would_swallow_yes_or_an_option_label_is_refused();
    println!("a pattern that would swallow yes or an option label is refused: ok");
}

/// "a thumbs down rejects the entry before the next turn"
#[test]
fn a_thumbs_down_rejects_the_entry_before_the_next_turn() {
    let _lock = serial();
    rating_tests::thumbs_down_rejects_the_entry_before_the_next_turn();
    println!("a thumbs down rejects the entry before the next turn: ok");
}

/// "a rated down lesson is never saved again as it was"
#[test]
fn a_rated_down_lesson_is_never_saved_again_as_it_was() {
    let _lock = serial();
    rating_tests::rated_down_lesson_is_never_saved_again_as_it_was();
    println!("a rated down lesson is never saved again as it was: ok");
}

/// "a thumbs down on a local reply is queued for the grader"
#[test]
fn a_thumbs_down_on_a_local_reply_is_queued_for_the_grader() {
    let _lock = serial();
    rating_tests::thumbs_down_on_a_local_reply_is_queued_for_the_grader();
    println!("a thumbs down on a local reply is queued for the grader: ok");
}

/// "the grader promotes replaces or overrides and runs only between turns"
#[test]
fn the_grader_promotes_replaces_or_overrides_and_runs_only_between_turns() {
    let _lock = serial();
    grader_tests::grader_promotes_replaces_or_overrides_and_runs_only_between_turns();
    println!("the grader promotes replaces or overrides and runs only between turns: ok");
}

/// "each graded item adds one version stamped flywheel row"
#[test]
fn each_graded_item_adds_one_version_stamped_flywheel_row() {
    let _lock = serial();
    grader_tests::each_graded_item_adds_one_version_stamped_flywheel_row();
    println!("each graded item adds one version stamped flywheel row: ok");
}

/// "a torn last line is skipped and the rest of the queue is kept"
#[test]
fn a_torn_last_line_is_skipped_and_the_rest_of_the_queue_is_kept() {
    let _lock = serial();
    file_tests::torn_last_line_is_skipped_and_the_rest_of_the_queue_is_kept();
    println!("a torn last line is skipped and the rest of the queue is kept: ok");
}

/// "the teacher keeps layout caps and leaves protected files unchanged"
#[test]
fn the_teacher_keeps_layout_caps_and_leaves_protected_files_unchanged() {
    let _lock = serial();
    layout_tests::the_teacher_keeps_layout_caps_and_leaves_protected_files_unchanged();
    println!("the teacher keeps layout caps and leaves protected files unchanged: ok");
}
