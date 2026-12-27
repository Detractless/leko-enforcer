//! The list of models with added ones in it: where they sit, what removing one does, and that an
//! older settings file or a broken added list changes nothing for the built-in models. Also the
//! buttons of the one question a model on this Mac can lead to.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use leko_voice::model_choice::add_model::{added_forget::forget, use_helper, Helper};
use leko_voice::model_choice::chosen_model::load;
use leko_voice::model_choice::model_list::refresh_with;
use leko_voice::model_choice::{pick_word, picked_model::load_id};
use serde_json::{json, Value};

use crate::pick_lab::Pick;
use crate::scripted_thread::serial;

struct Helping;
impl Drop for Helping {
    fn drop(&mut self) {
        use_helper(None);
    }
}

fn only(tools: &'static [&str]) -> impl Fn(&str) -> bool {
    move |tool| tools.contains(&tool)
}

fn entry(id: &str, name: &str) -> Value {
    json!({"id": id, "name": name, "kind": "key", "service": "openai", "model": id})
}

/// A stand-in helper: `remove <id>` deletes the key file of that id, puts the prepared list in
/// place and logs its words. A file named `fail` makes it refuse.
fn stand_in(root: &Path) -> Helper {
    let (calls, keys, support) = (root.join("calls.log"), root.join("keys"), root.display());
    let body = format!(
        "#!/bin/sh\necho \"$*\" >> '{calls}'\n[ \"$1\" = remove ] || exit 2\n[ -f '{support}/fail' ] && {{ echo boom >&2; exit 1; }}\nrm -f '{keys}'/\"$2\"\ncp '{support}'/after-\"$2\".json '{support}/added-models.json'\necho '{{\"ok\":true,\"removed\":true}}'\n",
        calls = calls.display(),
        keys = keys.display(),
    );
    let exe = root.join("helper.sh");
    std::fs::write(&exe, body).unwrap();
    std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
    Helper { exe, extra: Vec::new() }
}

fn write_list(path: &Path, models: &[Value]) {
    std::fs::write(path, json!({"version": 1, "models": models}).to_string()).unwrap();
}

fn rows(world: &Pick) -> Vec<(String, String)> {
    world.disk()["modelList"].as_array().unwrap().iter().map(|r| (r["id"].as_str().unwrap().to_string(), r["state"].as_str().unwrap().to_string())).collect()
}

#[test]
fn removing_an_added_model_clears_its_key_and_its_choice() {
    let _lock = serial();
    let world = Pick::new();
    let root = world.root.path();
    let (a, b) = (entry("own-a", "Model A"), entry("own-b", "Model B"));
    write_list(&root.join("added-models.json"), &[a.clone(), b.clone()]);
    write_list(&root.join("after-own-a.json"), &[b.clone()]);
    write_list(&root.join("after-own-b.json"), &[a.clone()]);
    std::fs::create_dir_all(root.join("keys")).unwrap();
    for id in ["own-a", "own-b"] {
        std::fs::write(root.join("keys").join(id), "not-a-real-key").unwrap();
    }
    use_helper(Some(stand_in(root)));
    let _helping = Helping;
    world.put("own-a", &[], json!({}));

    // They are listed after the tools, ready, with their kind.
    refresh_with(&world.config, &root.join("instant"), &only(&["claude"]));
    let kinds: Vec<Value> = world.disk()["modelList"].as_array().unwrap().iter().map(|r| r["kind"].clone()).collect();
    assert_eq!(rows(&world).iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(), ["instant", "claude", "gemini", "codex", "own-a", "own-b"]);
    assert!(rows(&world)[4..].iter().all(|(_, state)| state == "ready") && kinds[4..] == [json!("key"), json!("key")] && kinds[..4].iter().all(Value::is_null));
    assert_eq!(pick_word("model_own-b", &world.config), Ok(()));
    assert_eq!(load_id(&world.config), "own-b");
    assert_eq!(pick_word("model_own-zzz", &world.config).is_err(), true, "an id that is not listed cannot be picked");
    assert_eq!(load_id(&world.config), "own-b");
    assert_eq!(pick_word("model_own-a", &world.config), Ok(()));

    // Removing the picked one: the helper is asked, its key and entry go, the choice moves on.
    let no_stop = |id: &str| panic!("a cloud model has no download to stop: {id}");
    assert!(!forget(&world.config, "own-zzz", &no_stop), "an id that is not an added model is left to the other removal");
    assert!(forget(&world.config, "own-a", &no_stop));
    let calls = std::fs::read_to_string(root.join("calls.log")).unwrap();
    assert_eq!(calls.trim(), format!("remove own-a --support-dir {}", root.display()));
    assert!(!root.join("keys/own-a").exists() && root.join("keys/own-b").exists(), "only its own key is gone");
    assert_eq!(rows(&world).iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(), ["instant", "claude", "gemini", "codex", "own-b"]);
    assert_eq!(load_id(&world.config), "instant", "the choice is no longer on the removed model");
    assert!(pick_word("model_own-a", &world.config).is_err());

    // A helper that fails changes nothing: the entry, the key and the choice stay.
    assert_eq!(pick_word("model_own-b", &world.config), Ok(()));
    std::fs::write(root.join("fail"), "").unwrap();
    assert!(forget(&world.config, "own-b", &no_stop));
    assert!(root.join("keys/own-b").exists());
    assert_eq!(load_id(&world.config), "own-b");
    assert!(rows(&world).iter().any(|(id, _)| id == "own-b"));
}

#[test]
fn older_files_load_unchanged() {
    let _lock = serial();
    let world = Pick::new();
    let root = world.root.path();
    let old = json!({"theme": "dark", "chosenModel": "claude", "hiddenModels": ["gemini"], "custom": {"keep": 1},
        "modelList": [{"id": "instant", "name": "Instant", "group": "device", "state": "ready"}, {"id": "claude", "name": "Claude", "group": "tool", "state": "ready"}]});
    std::fs::write(&world.config, old.to_string()).unwrap();
    let (_, instant) = (0, root.join("instant"));
    refresh_with(&world.config, &instant, &only(&["claude"]));
    let expected = json!([
        {"id": "instant", "name": "Instant", "group": "device", "state": "ready"},
        {"id": "claude", "name": "Claude", "group": "tool", "state": "ready"},
        {"id": "gemini", "name": "Gemini", "group": "tool", "state": "connect"},
        {"id": "codex", "name": "Codex", "group": "tool", "state": "connect"},
    ]);
    // Instant also carries the size of its made-up folder; the rest of the list is the built-in one.
    let built_in = |cfg: &Value| {
        let mut list = cfg["modelList"].clone();
        assert!(list[0]["bytes"].as_u64().is_some_and(|b| b > 0), "Instant carries its folder size");
        list[0].as_object_mut().unwrap().remove("bytes");
        list
    };
    let cfg = world.disk();
    assert_eq!(built_in(&cfg), expected, "no added file: the list is the built-in one");
    assert_eq!((cfg["theme"].as_str(), cfg["hiddenModels"].clone(), cfg["custom"]["keep"].as_i64()), (Some("dark"), json!(["gemini"]), Some(1)));
    assert_eq!(load(&world.config), "claude");
    assert!(!root.join("added-models.json").exists(), "reading the list never creates the file");

    // A broken added list adds no row, and the file is left byte for byte.
    let broken = "{\"version\":1,\"models\":[";
    std::fs::write(root.join("added-models.json"), broken).unwrap();
    refresh_with(&world.config, &instant, &only(&["claude"]));
    assert_eq!(built_in(&world.disk()), expected);
    assert_eq!(std::fs::read_to_string(root.join("added-models.json")).unwrap(), broken);

    // An entry with fields this version does not know is still listed.
    let mut extra = entry("own-new", "Newer");
    extra["something_new"] = json!({"a": 1});
    write_list(&root.join("added-models.json"), &[extra]);
    use_helper(Some(stand_in(root)));
    let _helping = Helping;
    refresh_with(&world.config, &instant, &only(&["claude"]));
    assert_eq!(rows(&world).last(), Some(&("own-new".to_string(), "ready".to_string())));
    assert_eq!(load(&world.config), "claude", "the saved choice stays");
}

/// The schedule question after a model on this Mac left the time out: its buttons are open and work,
/// and any other sentence goes back to the model, so "at night" is not lost.
#[test]
fn the_question_a_model_on_this_mac_leads_to_is_open_with_its_buttons() {
    use crate::lab::reply;
    let _lock = serial();
    let bare = || reply("", json!([{"tool": "add_rule", "sites": ["x.com"]}]));
    let open = |chat: &crate::lab::ChatLab| chat.open_node().unwrap_or_default();
    let (mut chat, _helping) = crate::turn_tests::setup_on_this_mac(vec![]);
    chat.say_to("The red part.", bare());
    assert_eq!((open(&chat).as_str(), chat.asks()), ("ask_schedule", 1));
    let footer = leko_voice::conversation::footer_of(&chat.lab.thread.ctx);
    let labels: Vec<&str> = footer["options"].as_array().unwrap().iter().map(|o| o["label"].as_str().unwrap()).collect();
    assert_eq!(labels, ["Time-Based", "Usage-Based"]);
    // A button, or its words alone, is the app's own next step, and so is what follows it.
    chat.say("time based");
    assert_eq!((open(&chat).as_str(), chat.asks()), ("ask_time_kind", 1), "the model is not asked for a button");
    chat.say("always on");
    assert_eq!(chat.asks(), 1);

    // Anything else is for the model: hours it reads make the rule, and the question is gone.
    let (mut chat, _helping) = crate::turn_tests::setup_on_this_mac(vec![]);
    chat.say_to("The red part.", bare());
    let night = json!([{"tool": "add_rule", "sites": ["x.com"], "days": ["mon"], "start": "22:00", "end": "23:00"}]);
    let said = chat.say_to("Mondays from 10 to 11 at night, time based.", reply("", night));
    assert!(chat.saved().is_empty() && chat.asks() == 2 && open(&chat) == "review_rule", "a draft first: {said}");
    chat.yes();
    assert!(serde_json::to_string(&chat.saved()[0].schedule).unwrap().contains("1320") && chat.saved().len() == 1);
    assert_ne!(open(&chat), "ask_schedule");
    // Words that answer something else leave no half made rule behind.
    chat.say_to("The blue part.", reply("", json!([{"tool": "add_rule", "sites": ["cnn.com"]}])));
    assert_eq!(chat.say_to("What is that part?", reply("A part.", json!([]))), "A part.");
    assert!(chat.lab.thread.ctx.dialog.frame.draft.is_none() && chat.saved().len() == 1);
    // A model that fails leaves the question to Instant, which reads a plain length.
    chat.say_to("The blue part.", reply("", json!([{"tool": "add_rule", "sites": ["cnn.com"]}])));
    chat.raw_for(chat.asks() + 1, "not json at all");
    let said = chat.say("for 45 minutes");
    assert!(said.starts_with("My model did not answer"), "{said}");
    assert!(chat.lab.thread.ctx.dialog.frame.draft.as_ref().is_some_and(|draft| draft.minutes == Some(45)), "{said}");
}
