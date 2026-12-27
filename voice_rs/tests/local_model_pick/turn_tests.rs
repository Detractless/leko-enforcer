//! Real turns through the fake tool: who answers when a turn needs an on-device model, the line
//! that names the model that answered, and the id in the decision log.

use std::sync::Arc;

use leko_voice::model_choice::model_list::needs_model;
use leko_voice::model_choice::picked_model::wanted;
use leko_voice::replies::handle_voice_turn_cancellable;
use leko_voice::workers::{SttBackend, TtsBackend};
use serde_json::json;

use crate::harness::{Lab, UNSUPPORTED};
use crate::lab::Pick;
use crate::scripted_thread::{serial, site_rule, Thread};

struct NoStt;
impl SttBackend for NoStt {
    fn transcribe_primary(&self, _: &[f32]) -> Result<String, String> { Ok(String::new()) }
    fn is_loaded(&self) -> bool { false }
    fn unload(&self) {}
}

struct Said(Arc<std::sync::Mutex<Vec<String>>>);
impl TtsBackend for Said {
    fn speak(&self, text: &str) -> Result<(), String> {
        self.0.lock().unwrap().push(text.to_string());
        Ok(())
    }
    fn is_loaded(&self) -> bool { false }
    fn unload(&self) {}
}

/// A lab whose fake tool fails every call, and a world with Qwen 4 ready and `chosen` picked.
fn setup(chosen: &str) -> (Lab, Pick) {
    let mut lab = Lab::new();
    std::env::set_var("LEKO_TEACHER_FAKE_CLI", &lab.fake);
    lab.raw_out("");
    lab.exit_code(1);
    lab.thread = Thread::with(vec![site_rule("yt", "Block YouTube", &["youtube.com"], true)]);
    let world = Pick::new();
    world.install("qwen-4");
    world.put(chosen, &[("qwen-4", "Qwen 4", "ready")], json!({}));
    (lab, world)
}

fn say(lab: &mut Lab, world: &Pick, text: &str) -> String {
    let tts = Said(Arc::clone(&lab.thread.said));
    handle_voice_turn_cancellable(&lab.router, &NoStt, &tts, &mut lab.thread.ctx, &[], text, &lab.thread.rules, &world.config, &lab.log, None)
        .unwrap().speech.unwrap_or_default()
}

fn engines(lab: &Lab) -> Vec<String> {
    lab.log_rows().iter().filter_map(|r| r["engine"].as_str().map(str::to_string)).collect()
}

pub fn a_turn_that_needs_an_on_device_model_uses_the_first_one_that_is_ready() {
    let _lock = serial();
    // The picked listed model answers, on its own folder.
    let (mut lab, world) = setup("qwen-4");
    let said = say(&mut lab, &world, UNSUPPORTED);
    assert_ne!(said, needs_model());
    assert_eq!(wanted(), Some(world.folder("qwen-4")));
    drop(world);
    // Instant picked and ready: Instant answers on the default folder.
    let (mut lab2, world) = setup("instant");
    say(&mut lab2, &world, UNSUPPORTED);
    assert_eq!(wanted(), None);
    assert_eq!(engines(&lab2), ["glide"]);
    // A pick whose files are gone falls back to Instant.
    world.remove("qwen-4");
    world.put("qwen-4", &[("qwen-4", "Qwen 4", "ready")], json!({}));
    say(&mut lab2, &world, UNSUPPORTED);
    assert_eq!(wanted(), None);
    // Instant not ready and Qwen 4 ready: the first ready listed model answers.
    world.install("qwen-4");
    world.set_state("instant", "missing");
    std::fs::remove_dir_all(world.root.path().join("instant")).unwrap();
    let said = say(&mut lab2, &world, UNSUPPORTED);
    assert_ne!(said, needs_model());
    assert_eq!(wanted(), Some(world.folder("qwen-4")));
    // Nothing ready: the one plain reply.
    world.remove("qwen-4");
    assert_eq!(say(&mut lab2, &world, UNSUPPORTED), needs_model());
}

pub fn the_fallback_line_and_the_decision_log_name_the_model_that_answered() {
    let _lock = serial();
    // Claude fails and Instant is ready: the line names Instant and the log keeps the router's name.
    let (mut lab, world) = setup("claude");
    let said = say(&mut lab, &world, UNSUPPORTED);
    assert!(said.starts_with("Claude did not answer, so Instant answered."), "{said:?}");
    assert_eq!(engines(&lab), ["glide"]);
    drop(world);
    // Claude fails and only Qwen 4 is ready: the line and the log name it.
    let (mut other, world) = setup("claude");
    world.set_state("instant", "missing");
    std::fs::remove_dir_all(world.root.path().join("instant")).unwrap();
    let said = say(&mut other, &world, UNSUPPORTED);
    assert!(said.starts_with("Claude did not answer, so Qwen 4 answered."), "{said:?}");
    assert_eq!(engines(&other), ["qwen-4"]);
    assert_eq!(wanted(), Some(world.folder("qwen-4")));
    // The picked listed model decides without a tool: no line, its id in the log.
    drop(world);
    let (mut last, world) = setup("qwen-4");
    let said = say(&mut last, &world, UNSUPPORTED);
    assert!(!said.contains("answered."), "{said:?}");
    assert_eq!(engines(&last), ["qwen-4"]);
}
