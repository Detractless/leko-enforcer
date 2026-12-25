//! A free talk with a picked cloud model: real turns through the real turn path with a fake tool
//! that gives scripted replies. Tests run one at a time because they share the process environment.

#[path = "../live_teacher/harness.rs"]
#[allow(dead_code)]
mod harness;

#[path = "../dialogue_spec/scripted_thread.rs"]
#[allow(dead_code)]
mod scripted_thread;

mod answer_tests;
mod change_tests;
mod fallback_tests;
mod lab;
mod refusal_tests;
mod source_scan;
mod talk_tests;
