//! Models that run on this Mac, as the voice service sees them: a file the user picked or a model
//! fetched from Hugging Face. The helper is a stand-in script, llama.cpp is never run, the Trash is
//! a stand-in and every folder is a temporary one.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use leko_core::model_catalog::added_list::AddedEntry;
use leko_voice::model_choice::add_model::added_forget::forget_with;
use leko_voice::model_choice::add_model::added_settings::{settings_for, use_local_limit};
use leko_voice::model_choice::add_model::{use_helper, Helper};
use leko_voice::model_choice::downloads::add_models::ListExtras;
use leko_voice::model_choice::local_runner::{self, held_id, use_llama};
use leko_voice::model_choice::model_list::{refresh_with, refresh_with_extras};
use leko_voice::model_choice::pick_word;
use leko_voice::model_choice::picked_model::load_id;
use serde_json::{json, Value};

use crate::lab::{reply, ChatLab};
use crate::pick_lab::Pick;
use crate::scripted_thread::serial;

const HUB_FILE: &str = "small-Q4_K_M.gguf";

/// Puts everything a test changed back when it ends, and ends any runner it started.
struct Reset;
impl Drop for Reset {
    fn drop(&mut self) {
        local_runner::stop();
        use_llama(None);
        use_helper(None);
        use_local_limit(None);
    }
}

fn model_bytes() -> Vec<u8> {
    let mut b = b"GGUF".to_vec();
    b.extend(3u32.to_le_bytes());
    b.resize(2048, 7);
    b
}

fn file_entry(path: &Path) -> Value {
    json!({"id": "own-f", "name": "My file", "kind": "file", "path": path})
}

fn hub_entry() -> Value {
    json!({"id": "own-h", "name": "From the hub", "kind": "hub", "repo": "owner/small", "revision": "89abcdef0123456789abcdef0123456789abcdef", "file": HUB_FILE, "bytes": 2048, "sha256": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"})
}

fn key_entry() -> Value {
    json!({"id": "own-k", "name": "Cloud one", "kind": "key", "service": "openai", "model": "x"})
}

fn write_list(dir: &Path, name: &str, models: &[Value]) {
    std::fs::write(dir.join(name), json!({"version": 1, "models": models}).to_string()).unwrap();
}

/// A stand-in helper. `serve <id>` logs a start, waits for its input to close and logs an end.
/// `remove <id>` puts `after.json` in place as the list. Every call is logged in `calls.log`.
fn stand_in(root: &Path) -> Helper {
    let r = root.display();
    let body = format!(
        "#!/bin/sh\necho \"$*\" >> '{r}/calls.log'\ncase \"$1\" in\n  serve) echo \"start $2\" >> '{r}/events.log'; cat > /dev/null; echo \"end $2\" >> '{r}/events.log';;\n  remove) cp '{r}/after.json' '{r}/added-models.json'; echo '{{\"ok\":true,\"removed\":true}}';;\n  *) exit 2;;\nesac\n"
    );
    let exe = root.join("helper.sh");
    std::fs::write(&exe, body).unwrap();
    std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
    Helper { exe, extra: Vec::new() }
}

fn lines(path: PathBuf) -> Vec<String> {
    std::fs::read_to_string(path).unwrap_or_default().lines().map(str::to_string).collect()
}

fn events(root: &Path) -> Vec<String> {
    lines(root.join("events.log"))
}

/// Waits (at most five seconds) until the event log has `n` lines.
fn wait_for_events(root: &Path, n: usize) -> Vec<String> {
    let began = Instant::now();
    while events(root).len() < n && began.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(20));
    }
    events(root)
}

/// The download step of a removal that must not ask for one.
fn no_download(id: &str) {
    panic!("{id} has no download to stop");
}

fn only_claude(tool: &str) -> bool {
    tool == "claude"
}

/// A world with the stand-in helper, a model file of the user, a list of a file, a hub and a key
/// model, and llama.cpp found. Returns the world, the user's file and the guard.
fn world(llama: bool) -> (Pick, PathBuf, Reset) {
    let world = Pick::new();
    let root = world.root.path().to_path_buf();
    let mine = root.join("mine.gguf");
    std::fs::write(&mine, model_bytes()).unwrap();
    write_list(&root, "added-models.json", &[file_entry(&mine), hub_entry(), key_entry()]);
    write_list(&root, "after.json", &[hub_entry(), key_entry()]);
    use_helper(Some(stand_in(&root)));
    use_llama(Some(llama));
    world.put("instant", &[], json!({}));
    (world, mine, Reset)
}

fn state_of(world: &Pick, id: &str) -> String {
    let cfg = world.disk();
    cfg["modelList"].as_array().unwrap().iter().find(|r| r["id"] == id).map(|r| r["state"].as_str().unwrap().to_string()).unwrap_or_default()
}

fn refresh(world: &Pick) {
    refresh_with(&world.config, &world.root.path().join("instant"), &only_claude);
}

#[test]
fn a_missing_file_makes_the_model_not_ready_until_it_is_back() {
    let _lock = serial();
    let (world, mine, _reset) = world(true);
    let hub_file = world.folder("own-h").join(HUB_FILE);
    refresh(&world);
    assert_eq!((state_of(&world, "own-f"), state_of(&world, "own-h")), ("ready".into(), "missing".into()));
    assert_eq!(world.disk()["modelList"].as_array().unwrap().iter().find(|r| r["id"] == "own-f").unwrap()["kind"], "file", "the row keeps its kind");

    // A download in progress shows loading; the fetched file makes it ready.
    let loading = ListExtras { loading: vec!["own-h".into()], ..ListExtras::default() };
    refresh_with_extras(&world.config, &world.root.path().join("instant"), &only_claude, &loading);
    assert_eq!(state_of(&world, "own-h"), "loading");
    assert!(pick_word("model_own-h", &world.config).is_err(), "a model that is still loading cannot be picked");
    std::fs::create_dir_all(hub_file.parent().unwrap()).unwrap();
    std::fs::write(&hub_file, model_bytes()).unwrap();
    refresh(&world);
    assert_eq!(state_of(&world, "own-h"), "ready");
    // A file that is not a model file is not ready either.
    std::fs::write(&hub_file, vec![b'a'; 2048]).unwrap();
    refresh(&world);
    assert_eq!(state_of(&world, "own-h"), "missing");

    // The user's file goes away: not ready, and the pick is refused and stays where it was.
    std::fs::remove_file(&mine).unwrap();
    refresh(&world);
    assert_eq!(state_of(&world, "own-f"), "missing");
    assert!(pick_word("model_own-f", &world.config).is_err());
    assert_eq!(load_id(&world.config), "instant");
    assert!(events(world.root.path()).is_empty(), "no runner was started for a model that is not ready");
    // It comes back: ready again, and it can be picked.
    std::fs::write(&mine, model_bytes()).unwrap();
    refresh(&world);
    assert_eq!(state_of(&world, "own-f"), "ready");
    assert_eq!(pick_word("model_own-f", &world.config), Ok(()));
    assert_eq!(load_id(&world.config), "own-f");
}

#[test]
fn the_runner_lives_only_while_its_model_is_picked() {
    let _lock = serial();
    let (world, mine, _reset) = world(true);
    let root = world.root.path().to_path_buf();
    let hub_file = world.folder("own-h").join(HUB_FILE);
    std::fs::create_dir_all(hub_file.parent().unwrap()).unwrap();
    std::fs::write(&hub_file, model_bytes()).unwrap();
    refresh(&world);

    assert_eq!(pick_word("model_own-f", &world.config), Ok(()));
    assert_eq!(wait_for_events(&root, 1), ["start own-f"]);
    let call = lines(root.join("calls.log"));
    assert_eq!(call, [format!("serve own-f --support-dir {}", root.display())], "the helper gets the id and the folder, never a password");
    // The same pick again starts nothing more.
    assert_eq!(pick_word("model_own-f", &world.config), Ok(()));
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(events(&root), ["start own-f"]);
    assert_eq!(held_id().as_deref(), Some("own-f"));

    // Another local model: the first runner ends before the second one starts.
    assert_eq!(pick_word("model_own-h", &world.config), Ok(()));
    assert_eq!(wait_for_events(&root, 3), ["start own-f", "end own-f", "start own-h"]);
    // A cloud model, then Instant: nothing runs.
    assert_eq!(pick_word("model_own-k", &world.config), Ok(()));
    assert_eq!(events(&root), ["start own-f", "end own-f", "start own-h", "end own-h"]);
    assert_eq!(held_id(), None);
    assert_eq!(pick_word("model_own-f", &world.config), Ok(()));
    assert_eq!(wait_for_events(&root, 5).last().map(String::as_str), Some("start own-f"));
    assert_eq!(pick_word("model_instant", &world.config), Ok(()));
    assert_eq!(events(&root).len(), 6);
    assert_eq!(events(&root)[5], "end own-f");
    assert_eq!(held_id(), None);

    // Removing the picked model ends its runner first.
    assert_eq!(pick_word("model_own-f", &world.config), Ok(()));
    assert_eq!(wait_for_events(&root, 7).len(), 7);
    // (Removing another local model first leaves this one's runner alone.)
    write_list(&root, "after.json", &[file_entry(&mine), key_entry()]);
    assert!(forget_with(&world.config, "own-h", &|_| Ok(()), &|_| {}));
    assert_eq!((events(&root).len(), held_id().as_deref()), (7, Some("own-f")));
    write_list(&root, "added-models.json", &[file_entry(&mine), hub_entry(), key_entry()]);
    write_list(&root, "after.json", &[hub_entry(), key_entry()]);
    refresh(&world);
    assert!(forget_with(&world.config, "own-f", &|_| panic!("a file model never reaches the Trash"), &no_download));
    assert_eq!(events(&root).last().map(String::as_str), Some("end own-f"));
    assert_eq!(held_id(), None);
    // The service ending ends it too.
    assert_eq!(pick_word("model_own-h", &world.config), Ok(()));
    assert_eq!(wait_for_events(&root, 9).last().map(String::as_str), Some("start own-h"));
    local_runner::stop();
    assert_eq!(events(&root).len(), 10);
    assert_eq!(events(&root)[9], "end own-h");
}

#[test]
fn without_llama_cpp_the_local_ways_say_so() {
    let _lock = serial();
    let (world, _mine, _reset) = world(false);
    let root = world.root.path().to_path_buf();
    std::fs::create_dir_all(world.folder("own-h")).unwrap();
    std::fs::write(world.folder("own-h").join(HUB_FILE), model_bytes()).unwrap();
    refresh(&world);
    for id in ["own-f", "own-h"] {
        assert_eq!(state_of(&world, id), "connect", "{id} is not ready without llama.cpp");
        assert!(pick_word(&format!("model_{id}"), &world.config).is_err(), "{id} cannot be picked");
    }
    assert_eq!(state_of(&world, "own-k"), "ready", "a cloud model does not need it");
    assert_eq!(world.disk()["localRunner"], json!(false));
    assert_eq!(load_id(&world.config), "instant");
    assert!(lines(root.join("calls.log")).iter().all(|c| !c.starts_with("serve")), "no runner was asked for");

    use_llama(Some(true));
    refresh(&world);
    assert_eq!(world.disk()["localRunner"], json!(true));
    assert_eq!((state_of(&world, "own-f"), state_of(&world, "own-h")), ("ready".into(), "ready".into()));
}

fn set_up_chat(delay: u32) -> (ChatLab, Reset) {
    let chat = ChatLab::with(Vec::new());
    let rec = chat.lab.rec.display();
    let script = format!("#!/bin/sh\necho x >> \"{rec}/calls\"\nsleep {delay}\ncat > /dev/null\ncat \"{rec}/reply.1\" 2>/dev/null\nexit 0\n");
    std::fs::write(&chat.lab.fake, script).unwrap();
    let list = json!({"version": 1, "models": [{"id": "own-fake", "name": "My model", "kind": "file", "path": "/x/mine.gguf"}]});
    std::fs::write(chat.lab.support.join("added-models.json"), list.to_string()).unwrap();
    use_helper(Some(Helper { exe: chat.lab.fake.clone(), extra: Vec::new() }));
    chat.choose("own-fake");
    (chat, Reset)
}

#[test]
fn a_slow_local_model_hands_the_turn_to_instant() {
    let _lock = serial();
    // The call limit: 20 seconds for a model on this Mac, 8 for a cloud one.
    let tmp = tempfile::tempdir().unwrap();
    let helper = Helper { exe: PathBuf::from("/bin/sh"), extra: Vec::new() };
    let entry = |kind: &str, fields: Value| AddedEntry { id: "own-x".into(), name: "X".into(), kind: kind.into(), fields: fields.as_object().unwrap().clone() };
    let local = entry("file", json!({"path": "/x/a.gguf"}));
    let cloud = entry("key", json!({"service": "openai", "model": "m"}));
    assert!(local.is_local() && !cloud.is_local());
    assert_eq!(settings_for(&local, tmp.path(), &helper).unwrap().0.live_timeout_ms, 20_000);
    assert_eq!(settings_for(&cloud, tmp.path(), &helper).unwrap().0.live_timeout_ms, 8_000);

    // A model that needs 9 seconds (more than a cloud model gets) still answers.
    let (mut chat, _reset) = set_up_chat(9);
    let said = chat.say_to("what do you think of it", reply("Looks good to me.", json!([])));
    assert_eq!(said, "Looks good to me.");
    assert_eq!(chat.last_row()["path"], "harness");

    // One that is slower than its limit hands the turn to Instant, with one line that names it.
    use_local_limit(Some(1500));
    let (mut slow, _reset) = set_up_chat(6);
    let said = slow.say("Turn off YouTube.");
    assert!(said.starts_with("My model took too long, so Instant answered."), "{said:?}");
    assert_eq!(slow.last_row()["model_fallback"].as_str(), Some("timeout"));
}

#[test]
fn removing_a_file_model_never_touches_the_users_file() {
    let _lock = serial();
    let (world, mine, _reset) = world(true);
    let root = world.root.path().to_path_buf();
    let before = (std::fs::read(&mine).unwrap(), std::fs::metadata(&mine).unwrap().modified().unwrap());
    let trashed = std::sync::Mutex::new(Vec::<PathBuf>::new());
    let stand_in_trash = |folder: &Path| -> Result<(), String> {
        trashed.lock().unwrap().push(folder.to_path_buf());
        Ok(())
    };
    refresh(&world);
    assert!(forget_with(&world.config, "own-f", &stand_in_trash, &no_download));
    assert!(trashed.lock().unwrap().is_empty(), "a file model never reaches the Trash step");
    assert_eq!((std::fs::read(&mine).unwrap(), std::fs::metadata(&mine).unwrap().modified().unwrap()), before, "the user's file is the same");
    assert!(lines(root.join("calls.log")).contains(&format!("remove own-f --support-dir {}", root.display())));
    assert_eq!(state_of(&world, "own-f"), "", "it left the list");

    // A model fetched from the hub: its own folder, and only that, goes to the Trash step.
    std::fs::create_dir_all(world.folder("own-h")).unwrap();
    std::fs::write(world.folder("own-h").join(HUB_FILE), model_bytes()).unwrap();
    // The Trash step fails: the model stays on the list and the helper is not asked.
    let calls = lines(root.join("calls.log")).len();
    assert!(forget_with(&world.config, "own-h", &|_| Err("no room in the Trash".to_string()), &|_| {}));
    assert_eq!(lines(root.join("calls.log")).len(), calls);
    assert!(world.folder("own-h").join(HUB_FILE).exists());
    // Its download is stopped before anything moves, and what that left behind goes along.
    let partial = world.folder("own-h.partial");
    std::fs::create_dir_all(&partial).unwrap();
    let stopped = std::sync::Mutex::new(Vec::<String>::new());
    let stop = |id: &str| {
        assert!(trashed.lock().unwrap().is_empty(), "the download is stopped first");
        stopped.lock().unwrap().push(id.to_string());
    };
    assert!(forget_with(&world.config, "own-h", &stand_in_trash, &stop));
    assert_eq!(*stopped.lock().unwrap(), ["own-h"]);
    assert_eq!(*trashed.lock().unwrap(), [world.folder("own-h"), partial]);
    assert_eq!(std::fs::read(&mine).unwrap(), before.0, "the user's file is still the same");
}

#[test]
fn a_new_end_for_a_rule_that_runs_once_is_the_time_until_then() {
    use crate::turn_tests::setup_on_this_mac;
    let _lock = serial();
    let (mut chat, _helping) = setup_on_this_mac(vec![]);
    chat.say_to("the red part for an hour", reply("", json!([{"tool": "add_rule", "sites": ["x.com"], "minutes": 60}])));
    chat.yes();
    let id = chat.saved()[0].id.clone();
    let clock = |at: chrono::DateTime<chrono_tz::Tz>| at.format("%H:%M").to_string();
    let now = crate::scripted_thread::start_now();
    let here = now.moment.utc.with_timezone(&now.moment.zone);
    let end = clock(here + chrono::Duration::minutes(180));
    chat.say_to("the blue part", reply("", json!([{"tool": "set_schedule", "rule": id, "end": end}])));
    chat.yes();
    let leko_core::models::TimeBasedSchedule::OneTimeSchedule { start_at, end_at } = chat.saved()[0].schedule.time_based.clone() else { panic!("runs once") };
    let at = |text: &str| chrono::DateTime::parse_from_rfc3339(text).unwrap();
    let minutes = (at(&end_at) - at(&start_at)).num_minutes();
    assert!((179..=180).contains(&minutes), "{minutes}");
}
