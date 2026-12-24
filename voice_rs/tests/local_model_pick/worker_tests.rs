//! The worker and the picked model: its folder, one model loaded at most, and the idle rule. The
//! worker is a stand-in script; no model is loaded.

use std::time::Duration;

use leko_glide::scoring::Scorer;
use leko_glide::ChoiceRequest;
use leko_voice::model_choice::pick_word;
use leko_voice::workers::GlideWorker;
use serde_json::json;

use crate::lab::{alive, starts, Pick};

fn question() -> ChoiceRequest {
    ChoiceRequest {
        state: "A page.".into(),
        instructions: "Which?".into(),
        options: vec![("change_state".into(), "Change".into()), ("inspect_state".into(), "Inspect".into())],
    }
}

fn two_ready() -> Pick {
    let world = Pick::new();
    world.install("qwen-4");
    world.install("tiny-2");
    world.put("instant", &[("qwen-4", "Qwen 4", "ready"), ("tiny-2", "Tiny 2", "ready")], json!({}));
    world
}

pub fn the_worker_runs_on_the_picked_models_folder_and_only_one_is_ever_loaded() {
    let world = two_ready();
    let script = world.worker_script();
    let worker = GlideWorker::new(script.clone(), "cpu".into(), None, Duration::from_secs(300));
    // Instant is picked: the worker starts as before, with no folder.
    worker.score_choice(&question()).unwrap();
    assert_eq!(starts(&script), ["--ep cpu --no-sha"]);
    assert_eq!(alive(&script), 1);
    // Picking a listed model stops the running worker at once.
    pick_word("model_qwen-4", &world.config).unwrap();
    assert!(!worker.is_running(), "the old model is freed by the pick");
    assert_eq!((worker.exit_count(), alive(&script)), (1, 0));
    // The next turn starts it on the picked folder, through the existing option.
    worker.score_choice(&question()).unwrap();
    let want = format!("--ep cpu --no-sha --model-dir {}", world.folder("qwen-4").display());
    assert_eq!(starts(&script)[1], want);
    assert_eq!(alive(&script), 1);
    // Another listed model replaces it: never two loaded.
    pick_word("model_tiny-2", &world.config).unwrap();
    assert_eq!((worker.is_running(), alive(&script)), (false, 0));
    worker.score_choice(&question()).unwrap();
    assert_eq!(starts(&script)[2], format!("--ep cpu --no-sha --model-dir {}", world.folder("tiny-2").display()));
    assert_eq!(alive(&script), 1);
    // Picking the same one again keeps the running worker; Instant goes back to the default folder.
    pick_word("model_tiny-2", &world.config).unwrap();
    assert_eq!((worker.is_running(), starts(&script).len()), (true, 3));
    pick_word("model_instant", &world.config).unwrap();
    assert_eq!(alive(&script), 0);
    worker.score_choice(&question()).unwrap();
    assert_eq!(starts(&script)[3], "--ep cpu --no-sha");
    assert_eq!(alive(&script), 1);
    worker.stop();
    assert_eq!(alive(&script), 0);
}

pub fn an_added_model_is_loaded_only_for_a_turn_and_unloaded_when_idle() {
    let world = two_ready();
    let script = world.worker_script();
    let worker = GlideWorker::new(script.clone(), "cpu".into(), None, Duration::from_millis(150));
    pick_word("model_qwen-4", &world.config).unwrap();
    // The pick loads nothing: the worker starts when a turn needs it.
    std::thread::sleep(Duration::from_millis(60));
    assert_eq!((worker.is_running(), starts(&script).len(), alive(&script)), (false, 0, 0));
    worker.score_choice(&question()).unwrap();
    assert_eq!((worker.is_running(), starts(&script).len()), (true, 1));
    // Idle for longer than the timeout: it is unloaded, and the next turn loads it again.
    worker.maybe_unload_if_idle();
    assert!(worker.is_running(), "not yet idle");
    std::thread::sleep(Duration::from_millis(250));
    worker.maybe_unload_if_idle();
    assert_eq!((worker.is_running(), worker.exit_count(), alive(&script)), (false, 1, 0));
    worker.score_choice(&question()).unwrap();
    assert_eq!(starts(&script).len(), 2);
    assert!(starts(&script)[1].ends_with(&format!("--model-dir {}", world.folder("qwen-4").display())));
    worker.stop();
    // The service keeps its 300 second idle rule.
    let main = include_str!("../../src/main.rs");
    assert!(main.contains("LEKO_GLIDE_IDLE_UNLOAD_SECONDS") && main.contains(".unwrap_or(300)"));
}
