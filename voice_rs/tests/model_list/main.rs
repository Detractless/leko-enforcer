//! The list of models the voice service keeps for the Models page: the states, the saved file,
//! the switch words, connect and the turns with no model ready. No test opens a browser, reads the
//! live settings file or runs a real tool: folders are temporary and the tool search and the `open`
//! step are stand-ins. Tests run one at a time because some share the process environment.

#[path = "../dialogue_spec/scripted_thread.rs"]
#[allow(dead_code)]
mod scripted_thread;

#[path = "../live_teacher/harness.rs"]
#[allow(dead_code)]
mod harness;

mod list_tests;
mod switch_tests;
mod turn_tests;

use std::path::{Path, PathBuf};

use serde_json::Value;

/// A model folder the engine's own file check accepts. The weights are four bytes of nothing, so a
/// folder like this is "ready" only if the check reads files and loads no model.
pub fn good_folder(root: &Path) -> PathBuf {
    let dir = root.join("model");
    std::fs::create_dir_all(&dir).unwrap();
    let files = [
        ("tokenizer.json", "{}".to_string(), "tokenizer"),
        ("decision_config.json", r#"{"format_version":1,"backbone":"b","pooling":"mean","max_len":8,"trunc_head":2,"temperature":1.0,"model_name":"m","codes":["a"]}"#.to_string(), "config"),
        ("model.onnx", "nope".to_string(), "model"),
    ];
    let mut entries = Vec::new();
    for (name, text, role) in files {
        std::fs::write(dir.join(name), &text).unwrap();
        let sha = leko_glide::sha256_file(&dir.join(name)).unwrap();
        entries.push(format!(r#""{name}":{{"role":"{role}","bytes":{},"sha256":"{sha}"}}"#, text.len()));
    }
    std::fs::write(dir.join("manifest.json"), format!(r#"{{"format_version":1,"model_name":"m","files":{{{}}}}}"#, entries.join(","))).unwrap();
    dir
}

/// The settings file as a value.
pub fn disk(path: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// The ids of the list with their states, in order.
pub fn states(path: &Path) -> Vec<(String, String)> {
    disk(path)["modelList"].as_array().unwrap().iter().map(|e| (e["id"].as_str().unwrap().to_string(), e["state"].as_str().unwrap().to_string())).collect()
}

/// A stand-in tool search: only these tools are found.
pub fn only(names: &'static [&str]) -> impl Fn(&str) -> bool {
    move |tool| names.contains(&tool)
}

// The tests the contract names live here; each body is in the file beside this one.

#[test]
fn the_voice_service_writes_the_ordered_model_list_with_one_state_each() {
    list_tests::the_voice_service_writes_the_ordered_model_list_with_one_state_each();
}

#[test]
fn an_empty_or_half_filled_model_folder_is_missing_and_the_check_loads_nothing() {
    list_tests::an_empty_or_half_filled_model_folder_is_missing_and_the_check_loads_nothing();
}

#[test]
fn a_tool_that_is_not_found_is_connect_and_a_found_one_is_ready() {
    list_tests::a_tool_that_is_not_found_is_connect_and_a_found_one_is_ready();
}

#[test]
fn the_list_is_saved_by_rename_and_keeps_every_other_key() {
    list_tests::the_list_is_saved_by_rename_and_keeps_every_other_key();
}

#[test]
fn a_broken_settings_file_is_reported_in_one_line_and_never_overwritten() {
    list_tests::a_broken_settings_file_is_reported_in_one_line_and_never_overwritten();
}

#[test]
fn hiding_the_picked_model_moves_the_pick_and_an_unknown_id_changes_nothing() {
    switch_tests::hiding_the_picked_model_moves_the_pick_and_an_unknown_id_changes_nothing();
}

#[test]
fn connect_looks_again_and_opens_the_set_up_page_only_when_the_tool_is_missing() {
    switch_tests::connect_looks_again_and_opens_the_set_up_page_only_when_the_tool_is_missing();
}

#[test]
fn a_signed_out_tool_goes_back_to_connect_and_a_timeout_does_not() {
    turn_tests::a_signed_out_tool_goes_back_to_connect_and_a_timeout_does_not();
}

#[test]
fn a_message_with_no_model_ready_opens_the_models_page_and_is_not_an_error() {
    turn_tests::a_message_with_no_model_ready_opens_the_models_page_and_is_not_an_error();
}

#[test]
fn a_turn_that_needs_an_on_device_model_gets_one_plain_reply_when_none_is_ready() {
    turn_tests::a_turn_that_needs_an_on_device_model_gets_one_plain_reply_when_none_is_ready();
}
