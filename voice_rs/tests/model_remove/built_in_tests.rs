//! The four built-in models: remove, bring back, Instant as the fall-back, and an older file.

use std::path::PathBuf;
use std::sync::Arc;

use leko_voice::model_choice::downloads::add_models::Activity;
use leko_voice::model_choice::picked_model::{choose_device, here};
use leko_voice::model_choice::{is_word, model_list::needs_model};
use leko_voice::replies::handle_voice_turn_cancellable;
use leko_voice::workers::{SttBackend, TtsBackend};
use serde_json::json;

use crate::harness::{Lab, UNSUPPORTED};
use crate::rig::World;
use crate::scripted_thread::{serial, site_rule, Thread};

const ALL_TOOLS: &[&str] = &["claude", "gemini", "codex"];

fn ids(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

pub fn removing_a_tool_takes_its_row_off_the_list_and_offers_it_under_add_model() {
    let world = World::new(ALL_TOOLS, PathBuf::new());
    std::fs::write(&world.pick.config, r#"{"theme":"dark","hiddenModels":["claude"]}"#).unwrap();
    assert!(is_word("remove_model_claude"), "the word joins the check that takes the other model words");
    world.remove("claude");
    let cfg = world.disk();
    assert_eq!(cfg["removedModels"], json!(["claude"]));
    assert_eq!(cfg["hiddenModels"], json!([]), "its id leaves the hidden list");
    assert_eq!(world.list_ids(), ids(&["instant", "gemini", "codex"]));
    assert!(world.offer_ids().contains(&"claude".to_string()));
    assert!(cfg["addModels"].as_array().unwrap().contains(&json!({"id": "claude", "name": "Claude"})));
    assert!(world.trashed.lock().unwrap().is_empty() && world.instant_dir().exists(), "no folder is touched");
    // The same word a second time changes nothing, and the next check does not rebuild the row.
    let before = std::fs::read(&world.pick.config).unwrap();
    world.remove("claude");
    world.word("check_models");
    assert_eq!(std::fs::read(&world.pick.config).unwrap(), before);
    // Gemini and Codex go the same way; Instant stays as the last ready model.
    world.remove("gemini");
    world.remove("codex");
    assert_eq!(world.list_ids(), ids(&["instant"]));
    assert_eq!(world.disk()["removedModels"], json!(["claude", "gemini", "codex"]));
}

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

fn say(lab: &mut Lab, world: &World) -> String {
    let tts = Said(Arc::clone(&lab.thread.said));
    handle_voice_turn_cancellable(&lab.router, &NoStt, &tts, &mut lab.thread.ctx, &[], UNSUPPORTED, &lab.thread.rules, &world.pick.config, &lab.log, None)
        .unwrap().speech.unwrap_or_default()
}

pub fn instant_can_leave_the_list_and_still_answers_when_a_turn_needs_it() {
    let _lock = serial();
    let mut lab = Lab::new();
    std::env::set_var("LEKO_TEACHER_FAKE_CLI", &lab.fake);
    lab.raw_out("");
    lab.exit_code(1);
    lab.thread = Thread::with(vec![site_rule("yt", "Block YouTube", &["youtube.com"], true)]);
    let world = World::new(&["claude"], PathBuf::new());
    world.plain_config("instant");
    world.remove("instant");
    let cfg = world.disk();
    assert_eq!(cfg["removedModels"], json!(["instant"]));
    assert_eq!(world.list_ids(), ids(&["claude", "gemini", "codex"]));
    assert!(cfg["addModels"].as_array().unwrap().contains(&json!({"id": "instant", "name": "Instant"})));
    assert!(world.instant_dir().join("model.onnx").exists() && world.trashed.lock().unwrap().is_empty(), "none of its files is touched");
    // Instant is off the list but ready: it still answers a turn that needs a local model.
    let rows = json!([{"id": "claude", "name": "Claude", "group": "tool", "state": "ready"}]);
    std::fs::write(&world.pick.config, json!({"chosenModel": "instant", "modelList": rows, "removedModels": ["instant"]}).to_string()).unwrap();
    assert_eq!(choose_device(&world.pick.config, &here()).map(|c| c.id), Some("instant".to_string()));
    let said = say(&mut lab, &world);
    assert_ne!(said, needs_model());
    // Its files are gone: the turn gets the one plain reply, with no attempt to load them.
    std::fs::remove_dir_all(world.instant_dir()).unwrap();
    assert_eq!(choose_device(&world.pick.config, &here()), None);
    assert_eq!(say(&mut lab, &world), needs_model());
}

pub fn add_model_brings_a_removed_built_in_back_in_its_place_with_no_download() {
    let world = World::new(ALL_TOOLS, PathBuf::new());
    world.plain_config("instant");
    world.remove("claude");
    assert!(!world.list_ids().contains(&"claude".to_string()));
    world.downloads.get("claude");
    assert_eq!(world.disk()["removedModels"], json!([]));
    assert_eq!(world.list_ids(), ids(&["instant", "claude", "gemini", "codex"]), "back in its fixed place");
    assert!(!world.offer_ids().contains(&"claude".to_string()));
    // Nothing was downloaded, for it or for a built-in model that was never removed.
    world.downloads.get("gemini");
    let Activity { loading, tried } = world.activity.lock().unwrap().clone();
    assert!(loading.is_empty() && tried.is_empty(), "no download was started");
}

pub fn an_older_settings_file_without_the_removed_list_shows_every_model() {
    let world = World::new(ALL_TOOLS, PathBuf::new());
    world.plain_config("claude");
    world.word("check_models");
    assert_eq!(world.list_ids(), ids(&["instant", "claude", "gemini", "codex"]));
    assert!(world.disk().get("removedModels").is_none(), "a check adds no empty list");
    assert_eq!(world.chosen(), "claude");
    world.remove("codex");
    assert_eq!(world.disk()["removedModels"], json!(["codex"]), "the first remove adds the key");
}
