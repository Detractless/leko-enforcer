//! Models the user added (a cloud model by key, a command-line tool): they talk through the same
//! guarded harness as Claude, Codex and Gemini, a failed one is named and Instant answers, the
//! list shows them, and removing one clears it. The helper program is a stand-in script, no test
//! reaches a service or the real Keychain, and every folder is a temporary one. Tests run one at a
//! time because the helper, the places and the wanted folder are shared by the process.

#[path = "../live_teacher/harness.rs"]
#[allow(dead_code)]
mod harness;

#[path = "../dialogue_spec/scripted_thread.rs"]
#[allow(dead_code)]
mod scripted_thread;

#[path = "../harness_chat/lab.rs"]
#[allow(dead_code)]
mod lab;

#[path = "../local_model_pick/lab.rs"]
#[allow(dead_code)]
mod pick_lab;

mod description_tests;
mod list_tests;
mod local_tests;
mod source_scan;
mod turn_tests;
