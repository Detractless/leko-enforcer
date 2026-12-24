//! The word `remove_model_<id>`: what a remove does to the lists, the folder and the settings file.
//! Every test runs in a temporary world with a stand-in Trash that moves into a temporary folder,
//! a stand-in tool search and a stand-in worker. No test reaches the real Trash, the real models
//! folder or the home folder. Tests share the swapped places, so a world is held by one test.

#[path = "../local_model_pick/lab.rs"]
#[allow(dead_code)]
mod lab;

#[path = "../dialogue_spec/scripted_thread.rs"]
#[allow(dead_code)]
mod scripted_thread;

#[path = "../live_teacher/harness.rs"]
#[allow(dead_code)]
mod harness;

#[path = "../model_fetch_run/stand_in.rs"]
#[allow(dead_code)]
mod stand_in;

mod built_in_tests;
mod folder_tests;
mod rig;
mod rule_tests;

// The tests the contract names live here; each body is in the file beside this one.

#[test]
fn removing_a_tool_takes_its_row_off_the_list_and_offers_it_under_add_model() {
    built_in_tests::removing_a_tool_takes_its_row_off_the_list_and_offers_it_under_add_model();
}

#[test]
fn instant_can_leave_the_list_and_still_answers_when_a_turn_needs_it() {
    built_in_tests::instant_can_leave_the_list_and_still_answers_when_a_turn_needs_it();
}

#[test]
fn removing_a_downloaded_model_moves_only_its_folder_to_the_trash_and_offers_it_again() {
    folder_tests::removing_a_downloaded_model_moves_only_its_folder_to_the_trash_and_offers_it_again();
}

#[test]
fn an_unknown_or_odd_id_changes_nothing_and_moves_no_folder() {
    folder_tests::an_unknown_or_odd_id_changes_nothing_and_moves_no_folder();
}

#[test]
fn a_running_download_and_a_loaded_worker_are_stopped_before_the_folder_moves() {
    folder_tests::a_running_download_and_a_loaded_worker_are_stopped_before_the_folder_moves();
}

#[test]
fn the_last_ready_model_cannot_be_removed_and_added_models_count() {
    rule_tests::the_last_ready_model_cannot_be_removed_and_added_models_count();
}

#[test]
fn removing_the_picked_model_moves_the_pick_and_a_picked_added_model_keeps_its_place() {
    rule_tests::removing_the_picked_model_moves_the_pick_and_a_picked_added_model_keeps_its_place();
}

#[test]
fn add_model_brings_a_removed_built_in_back_in_its_place_with_no_download() {
    built_in_tests::add_model_brings_a_removed_built_in_back_in_its_place_with_no_download();
}

#[test]
fn the_removed_list_is_saved_by_rename_and_keeps_every_other_key() {
    rule_tests::the_removed_list_is_saved_by_rename_and_keeps_every_other_key();
}

#[test]
fn a_broken_settings_file_stops_a_remove_before_anything_moves() {
    rule_tests::a_broken_settings_file_stops_a_remove_before_anything_moves();
}

#[test]
fn an_older_settings_file_without_the_removed_list_shows_every_model() {
    built_in_tests::an_older_settings_file_without_the_removed_list_shows_every_model();
}

#[test]
fn a_failed_trash_step_leaves_the_model_and_its_folder_in_place() {
    folder_tests::a_failed_trash_step_leaves_the_model_and_its_folder_in_place();
}
