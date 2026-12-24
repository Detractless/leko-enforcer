//! The voice service side of a model download: one worker at a time, the words that start and
//! stop it, the events for the bar and the settings file. The worker is a shell script written by
//! the test, so nothing is downloaded and no outside address is reached. Folders are temporary.

mod stand_in;

use leko_core::model_catalog::Catalog;
use leko_voice::model_choice::downloads::add_models::{Activity, ListExtras, ADD_KEY};
use leko_voice::model_choice::model_list::{self, none_ready};
use serde_json::{json, Value};
use stand_in::{alive, good_folder, list_of, script, wait_until, Rig, LIST};

fn rig_with(body: &str) -> Rig {
    let tmp = tempfile::tempdir().unwrap();
    let worker = script(tmp.path(), "stand-in-worker", body);
    Rig::new(tmp, worker)
}

#[test]
fn a_second_tap_starts_no_second_download_and_another_model_waits_its_turn() {
    let tmp = tempfile::tempdir().unwrap();
    let log = tmp.path().join("starts.log");
    // The worker notes its start and then waits for its input to close, like the real one.
    let worker = script(tmp.path(), "stand-in-worker", &format!("echo \"start $1\" >> '{}'\ncat > /dev/null", log.display()));
    let rig = Rig::new(tmp, worker);
    let starts = || std::fs::read_to_string(&log).unwrap_or_default().lines().map(str::to_string).collect::<Vec<_>>();

    rig.downloads.get("tiny");
    wait_until("the first start", 10, || starts().len() == 1);
    rig.downloads.get("tiny");
    rig.downloads.get("small");
    rig.downloads.get("small");
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert_eq!(starts(), ["start tiny"], "a second tap and a waiting model start nothing");
    assert!(list_of(&rig.settings()).iter().any(|(id, s)| id == "small" && s == "loading"), "the waiting model shows as loading");

    // The first ends: the waiting model starts, and only then.
    rig.downloads.stop("tiny");
    wait_until("the second start", 10, || starts().len() == 2);
    assert_eq!(starts(), ["start tiny", "start small"]);
    wait_until("the first end", 10, || rig.ends() == [("tiny".to_string(), "stopped".to_string())]);
    rig.downloads.stop("small");
    wait_until("both ended", 10, || rig.ends().len() == 2);
    assert_eq!(starts().len(), 2, "nothing else started");
    // A waiting model can be taken off the queue before it starts.
    rig.downloads.get("tiny");
    rig.downloads.get("small");
    wait_until("the third start", 10, || starts().len() == 3);
    rig.downloads.stop("small");
    assert_eq!(rig.ends().last(), Some(&("small".to_string(), "stopped".to_string())));
    rig.downloads.stop_all();
}

#[test]
fn get_starts_the_worker_stop_and_exit_end_it_and_an_unknown_id_starts_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().display().to_string();
    // The worker has a child of its own that sleeps; both must end.
    let body = format!("echo $$ > '{dir}/leader-'$1\nsleep 300 &\necho $! > '{dir}/child-'$1\nwait");
    let rig = Rig::new(tmp, script(&std::path::PathBuf::from(&dir), "stand-in-worker", &body));
    let pid = |kind: &str, id: &str| std::fs::read_to_string(format!("{dir}/{kind}-{id}")).unwrap_or_default().trim().to_string();
    let both_up = |id: &str| !pid("leader", id).is_empty() && !pid("child", id).is_empty();

    // Words: only the two download words are taken here.
    assert!(leko_voice::model_choice::is_word("get_model_tiny") && leko_voice::model_choice::is_word("stop_model_tiny"));
    // An id that is not in the list, or one that carries more than an id, starts nothing.
    for bad in ["nope", "../tiny", "tiny; touch x", "TINY", ""] {
        rig.downloads.get(bad);
    }
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert!(pid("leader", "nope").is_empty() && rig.events().is_empty());
    assert!(std::fs::read_dir(&dir).unwrap().flatten().all(|e| !e.file_name().to_string_lossy().starts_with("leader-")), "no worker was started");

    // A listed id starts the worker; stop ends it and its child.
    rig.downloads.get("tiny");
    wait_until("the worker and its child", 10, || both_up("tiny"));
    let (leader, child) = (pid("leader", "tiny"), pid("child", "tiny"));
    assert!(alive(&leader) && alive(&child));
    rig.downloads.stop("tiny");
    wait_until("both gone", 10, || !alive(&leader) && !alive(&child));
    wait_until("the last event", 10, || rig.ends() == [("tiny".to_string(), "stopped".to_string())]);

    // app_exit: the stop of every download is done before it returns.
    rig.downloads.get("small");
    wait_until("the second worker", 10, || both_up("small"));
    let (leader, child) = (pid("leader", "small"), pid("child", "small"));
    rig.downloads.stop_all();
    wait_until("both gone after exit", 3, || !alive(&leader) && !alive(&child));
    // The exit word calls it.
    assert!(include_str!("../../src/settings_exit/app_exit.rs").contains("downloads::stop_live()"));
}

#[test]
fn progress_is_relayed_at_most_four_times_a_second_with_one_last_event() {
    // 100 progress lines, 10 ms apart, then the worker ends well.
    let body = r#"i=1
while [ $i -le 100 ]; do
  echo "{\"id\":\"$1\",\"percent\":$i,\"done\":$i,\"total\":100}"
  sleep 0.01
  i=$((i+1))
done"#;
    let rig = rig_with(body);
    rig.downloads.get("tiny");
    wait_until("the last event", 20, || !rig.ends().is_empty());
    std::thread::sleep(std::time::Duration::from_millis(200));
    let events = rig.events();
    let progress: Vec<_> = events.iter().filter(|s| s.event.get("percent").is_some()).collect();
    assert!(progress.len() >= 2, "{} progress events", progress.len());
    assert!(progress.len() < 100, "not one event for every line");
    for s in &progress {
        assert_eq!((s.event["type"].as_str(), s.event["id"].as_str()), (Some("model_progress"), Some("tiny")));
        assert!(s.event["percent"].as_u64().is_some_and(|p| p <= 100), "{}", s.event);
        assert!(s.event.get("status").is_none());
    }
    // No second of time holds more than 4 progress events.
    for first in &progress {
        let within = progress.iter().filter(|s| s.at >= first.at && s.at.duration_since(first.at) < std::time::Duration::from_secs(1)).count();
        assert!(within <= 4, "{within} events inside one second");
    }
    let last = events.last().unwrap();
    assert_eq!(rig.ends(), [("tiny".to_string(), "ready".to_string())], "exactly one last event");
    assert_eq!(last.event, json!({"type": "model_progress", "id": "tiny", "status": "ready"}), "and it comes after every percent");
    // Each way to end has its word.
    for (code, status) in [(3, "no_space"), (4, "offline"), (5, "failed"), (6, "stopped"), (9, "failed")] {
        let rig = rig_with(&format!("exit {code}"));
        rig.downloads.get("tiny");
        wait_until("the end", 10, || !rig.ends().is_empty());
        assert_eq!(rig.ends(), [("tiny".to_string(), status.to_string())], "code {code}");
    }
}

#[test]
fn a_finished_download_makes_the_model_ready_and_a_missing_worker_is_unavailable() {
    let tmp = tempfile::tempdir().unwrap();
    let (fixture, models) = (tmp.path().join("fixture"), tmp.path().join("models"));
    good_folder(&fixture);
    // The worker puts a good folder in place after a moment, like a finished download.
    let body = format!("sleep 0.3\nmkdir -p '{m}'\ncp -R '{f}' '{m}/tiny-route'", m = models.display(), f = fixture.display());
    let worker = script(tmp.path(), "stand-in-worker", &body);
    let rig = Rig::new(tmp, worker);
    std::fs::write(rig.settings(), r#"{"keep":"me"}"#).unwrap();
    rig.downloads.get("tiny");
    wait_until("the last event", 10, || !rig.ends().is_empty());
    let end = rig.events().into_iter().last().unwrap();
    assert_eq!(end.event["status"], "ready");
    // The list was worked out again before the bar heard "ready", so the row has its switch.
    assert!(end.list.contains(&("tiny".to_string(), "ready".to_string())), "{:?}", end.list);
    let saved: Value = serde_json::from_str(&std::fs::read_to_string(rig.settings()).unwrap()).unwrap();
    assert_eq!(saved["keep"], "me");
    assert!(saved[ADD_KEY].as_array().unwrap().iter().all(|e| e["id"] != "tiny"));
    assert!(!none_ready(&rig.settings()), "a ready listed model counts as a model on this Mac");

    // The worker program is not there: the tap ends as unavailable and nothing else happens.
    let lone = tempfile::tempdir().unwrap();
    let missing = lone.path().join("no-such-worker");
    let rig = Rig::new(lone, missing);
    rig.downloads.get("small");
    wait_until("the unavailable event", 10, || !rig.events().is_empty());
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(rig.events().len(), 1);
    assert_eq!(rig.events()[0].event, json!({"type": "model_progress", "id": "small", "status": "unavailable"}));
    assert!(!rig.models().exists(), "no folder was made");
    // A second tap is a fresh try and ends the same way.
    rig.downloads.get("small");
    wait_until("the second end", 10, || rig.events().len() == 2);
}

#[test]
fn add_models_and_loading_are_saved_by_rename_and_older_files_still_load() {
    let tmp = tempfile::tempdir().unwrap();
    let (settings, models) = (tmp.path().join("pill-config.json"), tmp.path().join("models"));
    let catalog = Catalog::parse(LIST).unwrap();
    let nothing_found = |_: &str| false;
    let dir = tmp.path().join("no-device-model");
    std::fs::write(&settings, r#"{"hiddenModels":["codex"],"modelSignedOut":[],"other":{"a":1}}"#).unwrap();

    // Models that are not on this Mac go to addModels with a size; every other key stays.
    let extras = ListExtras::build(&catalog, &models, &Activity::default());
    model_list::refresh_with_extras(&settings, &dir, &nothing_found, &extras);
    let saved: Value = serde_json::from_str(&std::fs::read_to_string(&settings).unwrap()).unwrap();
    assert_eq!(saved[ADD_KEY], json!([{"id": "tiny", "name": "Tiny", "size": "850 MB"}, {"id": "small", "name": "Small", "size": "1.5 GB"}]));
    assert_eq!((saved["hiddenModels"].clone(), saved["other"].clone()), (json!(["codex"]), json!({"a": 1})));
    assert_eq!(list_of(&settings).iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(), ["instant", "claude", "gemini", "codex"]);

    // A model that is loading is a row with the state loading, right after Instant, and leaves addModels.
    let loading = Activity { loading: vec!["tiny".to_string()], tried: vec!["tiny".to_string()] };
    model_list::refresh_with_extras(&settings, &dir, &nothing_found, &ListExtras::build(&catalog, &models, &loading));
    assert_eq!(list_of(&settings)[..2], [("instant".to_string(), "missing".to_string()), ("tiny".to_string(), "loading".to_string())]);
    let saved: Value = serde_json::from_str(&std::fs::read_to_string(&settings).unwrap()).unwrap();
    assert_eq!(saved[ADD_KEY], json!([{"id": "small", "name": "Small", "size": "1.5 GB"}]));
    // A model that was tried and did not finish keeps its row with the download mark (missing).
    let tried = Activity { loading: vec![], tried: vec!["tiny".to_string()] };
    model_list::refresh_with_extras(&settings, &dir, &nothing_found, &ListExtras::build(&catalog, &models, &tried));
    assert!(list_of(&settings).contains(&("tiny".to_string(), "missing".to_string())));
    // Saved by rename: the temporary file is gone and the folder holds only the settings file.
    let names: Vec<String> = std::fs::read_dir(tmp.path()).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
    assert!(!names.iter().any(|n| n.ends_with(".tmp")), "{names:?}");

    // An older file with neither key loads as before: with the shipped empty list nothing is added.
    let old = tmp.path().join("old-config.json");
    std::fs::write(&old, r#"{"modelList":[{"id":"instant","name":"Instant","group":"device","state":"ready"}],"x":1}"#).unwrap();
    assert!(!none_ready(&old));
    model_list::refresh_with(&old, &dir, &nothing_found);
    let after: Value = serde_json::from_str(&std::fs::read_to_string(&old).unwrap()).unwrap();
    assert!(after.get(ADD_KEY).is_none() && after["x"] == 1);
    assert_eq!(after["modelList"].as_array().unwrap().len(), 4);
    // A file that cannot be read is left exactly as it is.
    let broken = tmp.path().join("broken.json");
    std::fs::write(&broken, "{ not json").unwrap();
    model_list::refresh_with_extras(&broken, &dir, &nothing_found, &extras);
    assert_eq!(std::fs::read_to_string(&broken).unwrap(), "{ not json");
}
