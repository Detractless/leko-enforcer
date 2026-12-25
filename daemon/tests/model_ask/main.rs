//! The helper program `leko-model-ask`, run as a real program against a web server on a loopback
//! address that the tests write and a stand-in for the Keychain program. No test reaches the
//! internet or the real Keychain, and every folder is a temporary one.

mod add_tests;
mod chat_tests;
mod hub_tests;
mod key_tests;
mod rig;
mod runner_tests;
mod search_tests;
