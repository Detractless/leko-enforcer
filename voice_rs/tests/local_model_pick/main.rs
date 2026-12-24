//! A model added from the Add model page can be picked in the bar's list like Instant: who may be
//! picked, the worker's folder, who answers a turn, a pick whose model is gone and the older
//! settings file. No real model is loaded and the real models folder is never named: folders are
//! temporary, the worker is a stand-in script and the tool is the fake one. Tests run one at a time
//! because the places and the wanted folder are shared by the process.

#[path = "../dialogue_spec/scripted_thread.rs"]
#[allow(dead_code)]
mod scripted_thread;

#[path = "../live_teacher/harness.rs"]
#[allow(dead_code)]
mod harness;

mod lab;
mod pick_tests;
mod turn_tests;
mod worker_tests;

// The tests the contract names live here; each body is in the file beside this one.

#[test]
fn only_a_ready_listed_model_can_be_picked() {
    pick_tests::only_a_ready_listed_model_can_be_picked();
}

#[test]
fn the_worker_runs_on_the_picked_models_folder_and_only_one_is_ever_loaded() {
    worker_tests::the_worker_runs_on_the_picked_models_folder_and_only_one_is_ever_loaded();
}

#[test]
fn a_turn_that_needs_an_on_device_model_uses_the_first_one_that_is_ready() {
    turn_tests::a_turn_that_needs_an_on_device_model_uses_the_first_one_that_is_ready();
}

#[test]
fn the_fallback_line_and_the_decision_log_name_the_model_that_answered() {
    turn_tests::the_fallback_line_and_the_decision_log_name_the_model_that_answered();
}

#[test]
fn a_saved_pick_whose_model_is_gone_falls_back_and_is_saved_safely() {
    pick_tests::a_saved_pick_whose_model_is_gone_falls_back_and_is_saved_safely();
}

#[test]
fn an_older_settings_file_keeps_its_pick_and_behaves_as_before() {
    pick_tests::an_older_settings_file_keeps_its_pick_and_behaves_as_before();
}

#[test]
fn an_added_model_is_loaded_only_for_a_turn_and_unloaded_when_idle() {
    worker_tests::an_added_model_is_loaded_only_for_a_turn_and_unloaded_when_idle();
}
