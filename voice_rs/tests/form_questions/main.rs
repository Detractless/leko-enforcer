//! The contract `model-hears-everything`, part B: the app's own reader, with Instant picked. A
//! question on a form question or a card changes nothing, a command word acts in a short command
//! only, and "you pick" gives the default name. Real turns through the real turn path. Tests run
//! one at a time.

#[path = "../live_teacher/harness.rs"]
#[allow(dead_code)]
mod harness;

#[path = "../dialogue_spec/scripted_thread.rs"]
#[allow(dead_code)]
mod scripted_thread;

#[path = "../harness_chat/lab.rs"]
#[allow(dead_code)]
mod lab;

#[path = "../model_drafts/waiting_cards.rs"]
#[allow(dead_code)]
mod waiting_cards;

mod command_tests;
mod name_tests;
mod question_tests;
