//! The rule for the last model, the pick, the saved file and a broken settings file.

use std::path::PathBuf;

use leko_voice::model_choice::picked_model::{sync, wanted};
use serde_json::json;

use crate::rig::World;

fn bytes(world: &World) -> Vec<u8> {
    std::fs::read(&world.pick.config).unwrap()
}

pub fn the_last_ready_model_cannot_be_removed_and_added_models_count() {
    let world = World::new(&[], PathBuf::new());
    world.plain_config("instant");
    // Instant is the only model that is ready: the remove is refused and nothing changes.
    let before = bytes(&world);
    world.remove("instant");
    assert_eq!(bytes(&world), before);
    assert!(world.instant_dir().exists());
    // A downloaded model that is ready counts, so Instant may be hidden.
    world.pick.install("qwen-4");
    world.word("check_models");
    world.word("hide_model_instant");
    assert_eq!(world.disk()["hiddenModels"], json!(["instant"]), "an added model counts in the rule for hiding");
    // Qwen 4 is now the only model that is ready and shown: it cannot be removed.
    let before = bytes(&world);
    world.remove("qwen-4");
    assert_eq!(bytes(&world), before);
    assert!(world.pick.folder("qwen-4").exists() && world.trashed.lock().unwrap().is_empty());
    // With Instant shown again Qwen 4 is not the last one, and Instant may be removed while Qwen 4 is ready.
    world.word("show_model_instant");
    world.remove("instant");
    assert_eq!(world.disk()["removedModels"], json!(["instant"]), "a remove is not refused although a downloaded model is ready");
    assert_eq!(world.chosen(), "qwen-4");
    world.remove("qwen-4");
    assert!(world.pick.folder("qwen-4").exists(), "now Qwen 4 is the last one");
}

pub fn removing_the_picked_model_moves_the_pick_and_a_picked_added_model_keeps_its_place() {
    // Instant has no files, Qwen 4 is ready and picked, Claude and Gemini are found.
    let world = World::new(&["claude", "gemini"], PathBuf::new());
    world.pick.install("qwen-4");
    std::fs::remove_dir_all(world.instant_dir()).unwrap();
    world.pick.put("qwen-4", &[("qwen-4", "Qwen 4", "ready")], json!({}));
    sync(&world.pick.config);
    // Hiding, showing and removing another model keeps the pick on the downloaded model.
    world.word("hide_model_gemini");
    assert_eq!(world.chosen(), "qwen-4", "hiding Gemini does not read the added pick as Instant");
    world.word("show_model_gemini");
    world.remove("claude");
    assert_eq!((world.chosen(), wanted()), ("qwen-4".to_string(), Some(world.pick.folder("qwen-4"))));
    // Removing the model in use moves the pick to the first model that is ready and shown.
    world.remove("qwen-4");
    assert_eq!(world.chosen(), "gemini");
    assert_eq!(wanted(), None, "the worker goes back to the default folder");
    assert_eq!(world.in_trash(), ["qwen-4"]);
}

pub fn the_removed_list_is_saved_by_rename_and_keeps_every_other_key() {
    let world = World::new(&["claude", "gemini"], PathBuf::new());
    std::fs::write(&world.pick.config, r#"{"theme":"light","muteVoice":true,"modelTools":["claude"],"custom":{"a":1}}"#).unwrap();
    world.remove("claude");
    let cfg = world.disk();
    assert_eq!(cfg["removedModels"], json!(["claude"]));
    assert_eq!((cfg["theme"].as_str(), cfg["muteVoice"].as_bool(), cfg["custom"]["a"].as_i64()), (Some("light"), Some(true), Some(1)));
    assert!(!world.pick.config.with_extension("tmp").exists(), "no temp file is left");
    // The removed list goes through the one rename writer, not a plain file write.
    let source = include_str!("../../src/model_choice/removal/removed_list.rs");
    assert!(source.contains("write_key(") && !source.contains("fs::write") && !source.contains("File::create"));
    // A save that cannot finish leaves the file exactly as it was.
    std::fs::create_dir(world.pick.config.with_extension("tmp")).unwrap();
    let before = bytes(&world);
    world.remove("gemini");
    assert_eq!(bytes(&world), before);
}

pub fn a_broken_settings_file_stops_a_remove_before_anything_moves() {
    let world = World::new(&["claude"], PathBuf::new());
    world.pick.install("qwen-4");
    for text in ["", "{\"theme\":", "[1,2]"] {
        std::fs::write(&world.pick.config, text).unwrap();
        for id in ["qwen-4", "claude"] {
            world.remove(id);
            assert_eq!(std::fs::read_to_string(&world.pick.config).unwrap(), text, "{id}: nothing is overwritten");
        }
        assert!(world.pick.folder("qwen-4").exists() && world.trashed.lock().unwrap().is_empty(), "no folder moved for {text:?}");
    }
    // A missing file is handled like hiding and showing do: the first save creates it.
    std::fs::remove_file(&world.pick.config).unwrap();
    world.remove("claude");
    assert_eq!(world.disk()["removedModels"], json!(["claude"]));
}
