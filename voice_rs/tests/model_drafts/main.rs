//! The contract `model-change-drafts`: a change a picked model asks for is first shown as a draft
//! or a question, and nothing is saved until the user says yes. Real turns through the real turn
//! path with the fake model of `tests/harness_chat`. Tests run one at a time.

#[path = "../live_teacher/harness.rs"]
#[allow(dead_code)]
mod harness;

#[path = "../dialogue_spec/scripted_thread.rs"]
#[allow(dead_code)]
mod scripted_thread;

#[path = "../harness_chat/lab.rs"]
#[allow(dead_code)]
mod lab;

mod draft_tests;
mod hears_all_tests;
mod open_rule_tests;
mod press_tests;
mod question_tests;
mod waiting_cards;
