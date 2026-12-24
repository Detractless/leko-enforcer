//! Who can be picked, the step at start for a pick whose model is gone, and the older settings file.

use leko_voice::model_choice::chosen_model::load;
use leko_voice::model_choice::picked_model::{choose_device, here, settle, wanted};
use leko_voice::model_choice::pick_word;
use serde_json::json;

use crate::lab::Pick;

const BOTH: [(&str, &str, &str); 2] = [("qwen-4", "Qwen 4", "ready"), ("tiny-2", "Tiny 2", "ready")];

pub fn only_a_ready_listed_model_can_be_picked() {
    let world = Pick::new();
    world.install("qwen-4");
    world.put("instant", &[("qwen-4", "Qwen 4", "ready"), ("tiny-2", "Tiny 2", "missing")], json!({"hiddenModels": ["codex"]}));
    // A ready listed model is picked and saved with every other key kept.
    pick_word("model_qwen-4", &world.config).unwrap();
    let cfg = world.disk();
    assert_eq!((cfg["chosenModel"].as_str(), cfg["theme"].as_str(), cfg["custom"]["keep"].as_i64()), (Some("qwen-4"), Some("dark"), Some(1)));
    assert_eq!(wanted(), Some(world.folder("qwen-4")));
    // Anything else changes nothing, gives one plain line and leaves the folder as it was.
    let before = world.raw();
    world.install("tiny-2");
    for word in ["model_tiny-2", "model_nope", "model_", "model_Qwen 4", "model_qwen-4 "] {
        let why = pick_word(word, &world.config).expect_err(word);
        assert!(why.starts_with("[leko-voice] model: ") && why.ends_with("is not ready, the choice stays") && !why.contains('\n'), "{why}");
        assert_eq!(world.raw(), before, "{word} changes nothing");
        assert_eq!(wanted(), Some(world.folder("qwen-4")), "{word}");
    }
    // A hidden model and a model whose folder is gone now are not offered either.
    world.put("instant", &BOTH, json!({"hiddenModels": ["tiny-2"]}));
    assert!(pick_word("model_tiny-2", &world.config).is_err(), "hidden");
    world.remove("qwen-4");
    assert!(pick_word("model_qwen-4", &world.config).is_err(), "the saved row says ready but the files are gone");
    assert_eq!(world.disk()["chosenModel"], "instant");
    // The four built-in names are picked as before.
    pick_word("model_instant", &world.config).unwrap();
    assert_eq!(load(&world.config), "instant");
    assert_eq!(wanted(), None, "Instant uses the default folder");
}

pub fn a_saved_pick_whose_model_is_gone_falls_back_and_is_saved_safely() {
    let world = Pick::new();
    // The pick is a model whose files are gone: the first shown ready model takes over.
    world.put("qwen-4", &[("qwen-4", "Qwen 4", "ready")], json!({"hiddenModels": []}));
    let before = world.disk();
    let line = settle(&world.config).expect("one line");
    assert_eq!(line, "[leko-voice] model: qwen-4 is not ready, moved to instant");
    let mut after = world.disk();
    assert_eq!(after["chosenModel"], "instant");
    after["chosenModel"] = before["chosenModel"].clone();
    assert_eq!(after, before, "every other key is the same");
    assert!(!world.config.with_extension("tmp").exists(), "saved by rename");
    // An id nobody knows moves too, and a hidden Instant is passed over for the next one shown.
    world.install("tiny-2");
    world.put("ghost", &BOTH, json!({"hiddenModels": ["instant"]}));
    settle(&world.config).expect("one line");
    assert_eq!(world.disk()["chosenModel"], "tiny-2");
    assert_eq!(wanted(), Some(world.folder("tiny-2")), "the worker will run on it");
    // A pick that is ready stays, with no line and no write.
    let kept = world.raw();
    assert_eq!(settle(&world.config), None);
    assert_eq!(world.raw(), kept);
    // An unreadable or missing file stays byte for byte, and a missing one is not created.
    for text in ["{\"chosenModel\":\"ghost\"", "", "[1,2]"] {
        std::fs::write(&world.config, text).unwrap();
        assert_eq!(settle(&world.config), None);
        assert_eq!(world.raw(), text);
    }
    std::fs::remove_file(&world.config).unwrap();
    assert_eq!(settle(&world.config), None);
    assert!(!world.config.exists());
}

pub fn an_older_settings_file_keeps_its_pick_and_behaves_as_before() {
    let world = Pick::new();
    for chosen in ["instant", "claude", "gemini", "codex"] {
        let old = format!(r#"{{"theme":"light","chosenModel":"{chosen}","modelTools":["{chosen}"],"custom":7}}"#);
        std::fs::write(&world.config, &old).unwrap();
        assert_eq!(settle(&world.config), None, "{chosen}");
        assert_eq!(world.raw(), old, "{chosen}: nothing is rewritten");
        assert_eq!(wanted(), None, "{chosen}");
        let device = choose_device(&world.config, &here()).expect("Instant answers, as before");
        assert_eq!((device.id.as_str(), device.name.as_str(), device.dir), ("instant", "Instant", None), "{chosen}");
        assert_eq!(load(&world.config), chosen);
    }
    // A list with no added models and a built-in pick is left as it is.
    world.put("claude", &[], json!({}));
    let list_only = world.raw();
    assert_eq!(settle(&world.config), None);
    assert_eq!(world.raw(), list_only);
    // A word for an id the older file never had changes nothing.
    assert!(pick_word("model_qwen-4", &world.config).is_err());
    assert_eq!(world.raw(), list_only);
}
