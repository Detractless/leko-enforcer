//! The live Teacher through the real turn path, with a fake CLI script in a temporary folder. The
//! work lives in the sibling files; each named test here holds its quoted name and prints it when
//! it passes. Tests run one at a time because they share the process environment.

#[path = "../dialogue_spec/scripted_thread.rs"]
#[allow(dead_code)]
mod scripted_thread;

mod ask_tests;
mod finder_tests;
mod harness;
#[path = "../lock_reach/mod.rs"]
mod lock_reach;
mod policy_tests;
mod route_tests;
mod source_scan;
mod timeout_tests;

use scripted_thread::serial;

/// "no cli means no process on any turn and one lookup per session"
#[test]
fn no_cli_means_no_process_on_any_turn_and_one_lookup_per_session() {
    let _lock = serial();
    finder_tests::no_cli_no_process_one_lookup();
    println!("no cli means no process on any turn and one lookup per session: ok");
}

/// "a found cli turns the teacher on and enabled false turns it off"
#[test]
fn a_found_cli_turns_the_teacher_on_and_enabled_false_turns_it_off() {
    let _lock = serial();
    finder_tests::found_cli_on_and_enabled_false_off();
    println!("a found cli turns the teacher on and enabled false turns it off: ok");
}

/// "the cli is found in the user folders with the launch agent path"
#[test]
fn the_cli_is_found_in_the_user_folders_with_the_launch_agent_path() {
    let _lock = serial();
    finder_tests::cli_found_in_user_folders_with_launch_agent_path();
    println!("the cli is found in the user folders with the launch agent path: ok");
}

/// "backend command flags and models come from the policy file and no rust file names one"
#[test]
fn backend_command_flags_and_models_come_from_the_policy_file_and_no_rust_file_names_one() {
    let _lock = serial();
    policy_tests::flags_and_models_come_from_the_policy_file();
    println!("backend command flags and models come from the policy file and no rust file names one: ok");
}

/// "the words go on stdin and the argument list holds only policy flags"
#[test]
fn the_words_go_on_stdin_and_the_argument_list_holds_only_policy_flags() {
    let _lock = serial();
    policy_tests::words_go_on_stdin_and_arguments_are_policy_flags();
    println!("the words go on stdin and the argument list holds only policy flags: ok");
}

/// "each backend runs tool free in an empty folder with a short environment"
#[test]
fn each_backend_runs_tool_free_in_an_empty_folder_with_a_short_environment() {
    let _lock = serial();
    policy_tests::each_backend_runs_tool_free_in_an_empty_folder_with_a_short_environment();
    println!("each backend runs tool free in an empty folder with a short environment: ok");
}

/// "a broken teacher file turns the teacher off and is left untouched"
#[test]
fn a_broken_teacher_file_turns_the_teacher_off_and_is_left_untouched() {
    let _lock = serial();
    policy_tests::a_broken_teacher_file_turns_it_off_and_is_left_untouched();
    println!("a broken teacher file turns the teacher off and is left untouched: ok");
}

/// "a slow cli is cut off at the live timeout with its children and the turn is queued"
#[test]
fn a_slow_cli_is_cut_off_at_the_live_timeout_with_its_children_and_the_turn_is_queued() {
    let _lock = serial();
    timeout_tests::slow_cli_is_cut_off_at_the_live_timeout_and_queued();
    println!("a slow cli is cut off at the live timeout with its children and the turn is queued: ok");
}

/// "a cancelled turn kills the teacher call and saves nothing"
#[test]
fn a_cancelled_turn_kills_the_teacher_call_and_saves_nothing() {
    let _lock = serial();
    timeout_tests::cancelled_turn_kills_the_call_and_saves_nothing();
    println!("a cancelled turn kills the teacher call and saves nothing: ok");
}

/// "the teacher is asked only after the local path gives up"
#[test]
fn the_teacher_is_asked_only_after_the_local_path_gives_up() {
    let _lock = serial();
    ask_tests::teacher_is_asked_only_after_the_local_path_gives_up();
    println!("the teacher is asked only after the local path gives up: ok");
}

/// "the payload has only the allowed fields and never the full app list"
#[test]
fn the_payload_has_only_the_allowed_fields_and_never_the_full_app_list() {
    let _lock = serial();
    ask_tests::payload_has_only_the_allowed_fields_and_never_the_full_app_list();
    println!("the payload has only the allowed fields and never the full app list: ok");
}

/// "the same spec gives the same prompt bytes and the hash is logged"
#[test]
fn the_same_spec_gives_the_same_prompt_bytes_and_the_hash_is_logged() {
    let _lock = serial();
    ask_tests::same_spec_gives_same_prompt_bytes_and_the_hash_is_logged();
    println!("the same spec gives the same prompt bytes and the hash is logged: ok");
}

/// "anything but the agreed json is dropped and never spoken"
#[test]
fn anything_but_the_agreed_json_is_dropped_and_never_spoken() {
    let _lock = serial();
    ask_tests::anything_but_the_agreed_json_is_dropped_and_never_spoken();
    println!("anything but the agreed json is dropped and never spoken: ok");
}

/// "an answer that describes an outside app is refused and queued"
#[test]
fn an_answer_that_describes_an_outside_app_is_refused_and_queued() {
    let _lock = serial();
    ask_tests::answer_describing_an_outside_app_is_refused_and_queued();
    println!("an answer that describes an outside app is refused and queued: ok");
}

/// "a confident route runs the real handler and a sealed rule stays blocked"
#[test]
fn a_confident_route_runs_the_real_handler_and_a_sealed_rule_stays_blocked() {
    let _lock = serial();
    route_tests::confident_route_runs_the_real_handler_and_a_sealed_rule_stays_blocked();
    println!("a confident route runs the real handler and a sealed rule stays blocked: ok");
}

/// "an unsure route is saved pending and not acted on"
#[test]
fn an_unsure_route_is_saved_pending_and_not_acted_on() {
    let _lock = serial();
    route_tests::unsure_route_is_saved_pending_and_not_acted_on();
    println!("an unsure route is saved pending and not acted on: ok");
}

/// "the daily cap stops calls and survives a restart"
#[test]
fn the_daily_cap_stops_calls_and_survives_a_restart() {
    let _lock = serial();
    timeout_tests::daily_cap_stops_calls_and_survives_a_restart();
    println!("the daily cap stops calls and survives a restart: ok");
}

/// "three failures pause the teacher and a logged out cli turns it off"
#[test]
fn three_failures_pause_the_teacher_and_a_logged_out_cli_turns_it_off() {
    let _lock = serial();
    timeout_tests::three_failures_pause_and_a_logged_out_cli_turns_it_off();
    println!("three failures pause the teacher and a logged out cli turns it off: ok");
}

/// "the cli is started in one file the fake cli is debug only and no http crate was added"
#[test]
fn the_cli_is_started_in_one_file_the_fake_cli_is_debug_only_and_no_http_crate_was_added() {
    let _lock = serial();
    source_scan::the_cli_is_started_in_one_file_and_the_fake_is_debug_only();
    println!("the cli is started in one file the fake cli is debug only and no http crate was added: ok");
}

/// "live and grader effort come from the policy file and default to medium and high"
#[test]
fn live_and_grader_effort_come_from_the_policy_file_and_default_to_medium_and_high() {
    let _lock = serial();
    policy_tests::effort_comes_from_the_policy_file_and_defaults_to_medium_and_high();
    println!("live and grader effort come from the policy file and default to medium and high: ok");
}

/// "a stream result is read on the event or one level down"
#[test]
fn a_stream_result_is_read_on_the_event_or_one_level_down() {
    let _lock = serial();
    policy_tests::a_stream_result_is_read_on_the_event_or_one_level_down();
    println!("a stream result is read on the event or one level down: ok");
}
