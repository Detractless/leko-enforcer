//! The model picked in the chat bar, through the real turn path with the fake tool of the
//! Teacher's test lab. Tests run one at a time because they share the process environment.

#[path = "../dialogue_spec/scripted_thread.rs"]
#[allow(dead_code)]
mod scripted_thread;

#[path = "../live_teacher/harness.rs"]
#[allow(dead_code)]
mod harness;

mod greeting_turn_tests;
mod model_turn_tests;
mod turn_rig;
