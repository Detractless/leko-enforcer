//! Downloaded models: the folder move, odd ids, a stopped download and worker, a failed Trash step.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use leko_core::model_catalog::Catalog;
use leko_glide::scoring::Scorer;
use leko_glide::ChoiceRequest;
use leko_voice::model_choice::picked_model::wanted;
use leko_voice::model_choice::pick_word;
use leko_voice::model_choice::removal::folder_move::{folder_of, move_folder};
use leko_voice::workers::GlideWorker;
use serde_json::json;

use crate::rig::World;
use crate::stand_in::{alive, wait_until};

fn names(dir: &Path) -> Vec<String> {
    let mut found: Vec<String> = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    found.sort();
    found
}

pub fn removing_a_downloaded_model_moves_only_its_folder_to_the_trash_and_offers_it_again() {
    let world = World::new(&[], PathBuf::new());
    world.plain_config("instant");
    world.pick.install("qwen-4");
    world.pick.install("tiny-2");
    std::fs::create_dir(world.pick.root.path().join("models").join("other")).unwrap();
    // Qwen 4 was downloaded in this same run.
    world.activity.lock().unwrap().tried.push("qwen-4".to_string());
    world.word("check_models");
    assert_eq!(world.list_ids(), ["instant", "qwen-4", "tiny-2", "claude", "gemini", "codex"]);
    world.remove("qwen-4");
    assert_eq!(*world.trashed.lock().unwrap(), [world.pick.folder("qwen-4")], "the whole folder, nothing else");
    assert_eq!(names(&world.pick.root.path().join("models")), ["other", "tiny-2"]);
    assert_eq!(world.in_trash(), ["qwen-4"]);
    assert_eq!(world.list_ids(), ["instant", "tiny-2", "claude", "gemini", "codex"]);
    assert_eq!(world.offer_ids(), ["qwen-4"], "it is offered again, though it was downloaded in this run");
    assert!(world.disk().get("removedModels").is_none(), "a removed download needs no key");
}

pub fn an_unknown_or_odd_id_changes_nothing_and_moves_no_folder() {
    let world = World::new(&[], PathBuf::new());
    world.plain_config("instant");
    world.pick.install("qwen-4");
    world.word("check_models");
    let models = world.pick.root.path().join("models");
    let (file, listing) = (std::fs::read(&world.pick.config).unwrap(), names(&models));
    for id in ["", ".", "..", "../models", "qwen-4/..", "qwen-4/", "../../models", "a/b", "/", "/tmp", "..%2f", "nothing", "Qwen-4", "qwen-4 ", "models"] {
        world.remove(id);
        assert_eq!(std::fs::read(&world.pick.config).unwrap(), file, "{id:?}");
        assert_eq!(names(&models), listing, "{id:?}");
    }
    assert!(world.trashed.lock().unwrap().is_empty() && world.pick.root.path().join("models").exists());
    // A catalog whose folder name is not one plain name is never followed out of the models folder.
    let sha = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    for folder in ["../evil", "a/b", ".", "..", "/etc"] {
        let text = format!("[[model]]\nid = \"evil\"\nname = \"Evil\"\nrepo = \"made/up\"\nrevision = \"89abcdef0123456789abcdef0123456789abcdef\"\nfolder = \"{folder}\"\nkind = \"route\"\n[[model.file]]\nname = \"model.onnx\"\nbytes = 4\nsha256 = \"{sha}\"\n");
        if let Ok(catalog) = Catalog::parse(&text) {
            assert_eq!(folder_of(&catalog, &models, "evil"), None, "{folder}");
        }
    }
    assert_eq!(folder_of(&leko_voice::model_choice::picked_model::here().catalog, &models, "qwen-4"), Some(models.join("qwen-4")));
}

fn question() -> ChoiceRequest {
    ChoiceRequest { state: "A page.".into(), instructions: "Which?".into(), options: vec![("change_state".into(), "Change".into()), ("inspect_state".into(), "Inspect".into())] }
}

pub fn a_running_download_and_a_loaded_worker_are_stopped_before_the_folder_moves() {
    // The stand-in download worker writes into the model's folder and then waits.
    let body = "echo $$ > \"$0.pid\"\nmkdir -p \"$(dirname \"$0\")/models/$1\"\necho part > \"$(dirname \"$0\")/models/$1/part.bin\"\nexec sleep 30";
    let world = World::with_worker(&[], body);
    world.plain_config("instant");
    world.downloads.get("qwen-4");
    let (pid_file, part) = (world.pick.root.path().join("fetch.sh.pid"), world.pick.folder("qwen-4").join("part.bin"));
    wait_until("the worker writes into the folder", 10, || pid_file.exists() && part.exists() && std::fs::read_to_string(&pid_file).is_ok_and(|p| !p.trim().is_empty()));
    let pid = std::fs::read_to_string(&pid_file).unwrap().trim().to_string();
    assert!(alive(&pid));
    let (still_running, inner) = (Arc::new(AtomicBool::new(true)), world.trash());
    let flag = still_running.clone();
    world.downloads.remove("qwen-4", &move |folder: &Path| {
        flag.store(alive(&pid), Ordering::SeqCst);
        inner(folder)
    });
    assert!(!still_running.load(Ordering::SeqCst), "the download was stopped before the folder moved");
    assert_eq!(world.in_trash(), ["qwen-4"]);
    assert!(!world.pick.folder("qwen-4").exists());
    assert_eq!(world.offer_ids(), ["qwen-4", "tiny-2"]);
    // A worker that has Tiny 2 loaded is stopped before its folder moves.
    world.pick.install("tiny-2");
    world.pick.put("tiny-2", &[("tiny-2", "Tiny 2", "ready")], json!({}));
    pick_word("model_tiny-2", &world.pick.config).unwrap();
    let script = world.pick.worker_script();
    let worker = GlideWorker::new(script.clone(), "cpu".into(), None, Duration::from_secs(300));
    worker.score_choice(&question()).unwrap();
    assert_eq!((wanted(), crate::lab::alive(&script)), (Some(world.pick.folder("tiny-2")), 1));
    let (alive_at_move, inner) = (Arc::new(AtomicUsize::new(9)), world.trash());
    let (count, watched) = (alive_at_move.clone(), script.clone());
    world.downloads.remove("tiny-2", &move |folder: &Path| {
        count.store(crate::lab::alive(&watched), Ordering::SeqCst);
        inner(folder)
    });
    assert_eq!(alive_at_move.load(Ordering::SeqCst), 0, "the worker was stopped before the folder moved");
    assert!(!worker.is_running());
    assert_eq!(world.in_trash(), ["qwen-4", "tiny-2"]);
    worker.stop();
}

pub fn a_failed_trash_step_leaves_the_model_and_its_folder_in_place() {
    let world = World::new(&[], PathBuf::new());
    world.plain_config("instant");
    world.pick.install("qwen-4");
    world.word("check_models");
    world.trash_fails.store(true, Ordering::SeqCst);
    world.remove("qwen-4");
    assert!(world.pick.folder("qwen-4").exists(), "the folder is in place");
    assert_eq!(world.list_ids(), ["instant", "qwen-4", "claude", "gemini", "codex"], "the model stays on the list");
    assert_eq!(world.offer_ids(), ["tiny-2"], "only the model that is not on this Mac is offered");
    assert!(world.in_trash().is_empty());
    // The one plain line says so.
    let line = move_folder(&world.pick.folder("qwen-4"), &world.trash()).unwrap_err();
    assert!(line.starts_with("[leko-voice] model:") && line.contains("was not moved to the Trash") && line.contains("stays on the list"), "{line}");
    // The same remove works when the Trash step works.
    world.trash_fails.store(false, Ordering::SeqCst);
    world.remove("qwen-4");
    assert_eq!(world.in_trash(), ["qwen-4"]);
}
