use std::collections::HashMap;
use std::io::{Cursor, Read, Write};
use std::process::{Command, Stdio};

use leko_core::enforcement::browser_guard::{heartbeat_dir, pinned_origin, read_heartbeat, JsonRead, PINNED_GECKO_ID};
use leko_platform_macos::browser_host::heartbeat_message::handle;
use leko_platform_macos::browser_host::parent_browser::{find_browser, outermost_app, ProcInfo};
use leko_platform_macos::browser_host::serve;
use serde_json::{json, Value};

fn frame(value: &Value) -> Vec<u8> {
    let bytes = serde_json::to_vec(value).unwrap();
    let mut out = (bytes.len() as u32).to_ne_bytes().to_vec();
    out.extend(bytes);
    out
}

fn replies(mut raw: &[u8]) -> Vec<Value> {
    let mut found = Vec::new();
    while raw.len() >= 4 {
        let len = u32::from_ne_bytes(raw[..4].try_into().unwrap()) as usize;
        found.push(serde_json::from_slice(&raw[4..4 + len]).unwrap());
        raw = &raw[4 + len..];
    }
    found
}

fn beat(seq: u64) -> Value {
    json!({"type":"heartbeat","seq":seq,"sent_at":1000,"extension_version":"0.1.0","incognito_allowed":true})
}

fn origin_args() -> Vec<String> {
    vec![pinned_origin()]
}

fn chain(entries: &[(i32, i32, Option<&str>)]) -> impl Fn(i32) -> Option<ProcInfo> {
    let table: HashMap<i32, ProcInfo> = entries
        .iter()
        .map(|(pid, ppid, id)| (*pid, ProcInfo { ppid: *ppid, bundle_id: id.map(str::to_string) }))
        .collect();
    move |pid| table.get(&pid).cloned()
}

#[test]
fn host_records_heartbeats_under_the_parent_browser_and_rejects_forged_ones() {
    let support = tempfile::tempdir().unwrap();
    let dir = heartbeat_dir(support.path());
    let vivaldi = "com.vivaldi.Vivaldi";

    // A fake process tree: host -> renderer helper -> main Vivaldi -> launchd.
    let lookup = chain(&[
        (300, 200, Some("com.vivaldi.Vivaldi.helper")),
        (200, 100, Some("com.vivaldi.Vivaldi.helper")),
        (100, 1, Some(vivaldi)),
    ]);
    let parent = find_browser(300, &lookup);
    assert_eq!(parent.as_deref(), Some(vivaldi));
    assert_eq!(find_browser(100, &lookup).as_deref(), Some(vivaldi));

    // A message that claims to be Chrome, sent through a Vivaldi parent, lands only in Vivaldi's file.
    let mut forged = beat(7);
    forged["bundle_id"] = json!("com.google.Chrome");
    forged["browser"] = json!("com.google.Chrome");
    let reply = handle(&serde_json::to_vec(&forged).unwrap(), &origin_args(), parent.as_deref(), 5000, &dir);
    assert_eq!(reply, json!({"ok": true, "seq": 7}));
    match read_heartbeat(&dir, vivaldi) {
        JsonRead::Ok(record) => {
            assert_eq!(record.bundle_id, vivaldi);
            assert_eq!(record.seq, 7);
            assert_eq!(record.sent_at_ms, 1000);
            assert_eq!(record.received_at_ms, 5000);
            assert!(record.incognito_allowed);
        }
        other => panic!("vivaldi heartbeat missing: {other:?}"),
    }
    assert!(matches!(read_heartbeat(&dir, "com.google.Chrome"), JsonRead::Missing));

    // Wrong or missing origin, and malformed messages, record nothing and say ok:false.
    let other_dir = heartbeat_dir(&support.path().join("other"));
    let good = serde_json::to_vec(&beat(1)).unwrap();
    let wrong = vec!["chrome-extension://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/".to_string()];
    let bad_messages = [
        json!({"type":"heartbeat","sent_at":1,"extension_version":"1","incognito_allowed":true}),
        json!({"type":"heartbeat","seq":"1","sent_at":1,"extension_version":"1","incognito_allowed":true}),
        json!({"type":"heartbeat","seq":1,"extension_version":"1","incognito_allowed":true}),
        json!({"type":"heartbeat","seq":1,"sent_at":1,"incognito_allowed":true}),
        json!({"type":"heartbeat","seq":1,"sent_at":1,"extension_version":"1","incognito_allowed":"yes"}),
        json!({"type":"ping","seq":1,"sent_at":1,"extension_version":"1","incognito_allowed":true}),
    ];
    let mut attempts: Vec<Value> = vec![
        handle(&good, &wrong, Some(vivaldi), 1, &other_dir),
        handle(&good, &[], Some(vivaldi), 1, &other_dir),
        handle(&good, &["--parent-window=0".to_string()], Some(vivaldi), 1, &other_dir),
        handle(b"not json", &origin_args(), Some(vivaldi), 1, &other_dir),
        handle(&good, &origin_args(), None, 1, &other_dir),
    ];
    for message in &bad_messages {
        attempts.push(handle(&serde_json::to_vec(message).unwrap(), &origin_args(), Some(vivaldi), 1, &other_dir));
    }
    for reply in attempts {
        assert_eq!(reply["ok"], json!(false), "{reply}");
    }
    assert!(!other_dir.exists() || std::fs::read_dir(&other_dir).unwrap().next().is_none());

    // Firefox passes [manifest path, gecko id].
    let gecko = vec!["/x/com.leko.enforcer.json".to_string(), PINNED_GECKO_ID.to_string()];
    assert_eq!(handle(&good, &gecko, Some("org.mozilla.firefox"), 9, &other_dir)["ok"], json!(true));

    // A chain that never reaches a .app records nothing.
    let none = chain(&[(50, 40, None), (40, 1, None)]);
    assert_eq!(find_browser(50, &none), None);
    assert_eq!(find_browser(1, &none), None);

    // The loop answers every frame once and never echoes it.
    let mut input = Vec::new();
    input.extend(frame(&beat(11)));
    input.extend(frame(&beat(12)));
    let mut output = Vec::new();
    serve(&mut Cursor::new(input), &mut output, &origin_args(), Some(vivaldi), &|| 6000, &dir);
    assert_eq!(replies(&output), vec![json!({"ok":true,"seq":11}), json!({"ok":true,"seq":12})]);

    // The real binary, started by this test (not a browser), records nothing and does not echo.
    let real_support = tempfile::tempdir().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_leko-nmh"))
        .arg(pinned_origin())
        .env("LEKO_PILL_CONFIG_DIR", real_support.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(&frame(&beat(3))).unwrap();
    let mut raw = Vec::new();
    child.stdout.take().unwrap().read_to_end(&mut raw).unwrap();
    child.wait().unwrap();
    let answers = replies(&raw);
    assert_eq!(answers.len(), 1);
    assert_eq!(answers[0]["ok"], json!(false));
    assert!(answers[0].get("type").is_none(), "the frame was echoed");
    let real_dir = heartbeat_dir(real_support.path());
    assert!(!real_dir.exists() || std::fs::read_dir(&real_dir).unwrap().next().is_none());
}

#[test]
fn the_process_walk_stops_on_loops_and_long_chains() {
    let looping = chain(&[(10, 10, None)]);
    assert_eq!(find_browser(10, &looping), None);
    let mut entries: Vec<(i32, i32, Option<&str>)> = (2..40).map(|p| (p, p + 1, None)).collect();
    entries.push((40, 1, Some("com.google.Chrome")));
    assert_eq!(find_browser(2, &chain(&entries)), None, "too far up to count");
}

#[test]
fn host_accepts_any_parent_browser_app_and_rejects_non_apps_and_bad_ids() {
    let support = tempfile::tempdir().unwrap();
    let dir = heartbeat_dir(support.path());
    let codex = "com.openai.codex";

    // An unlisted fork: the host's parent is a helper inside the fork. The outermost .app wins.
    assert_eq!(
        outermost_app("/Applications/ChatGPT.app/Contents/Frameworks/Codex Framework.framework/Versions/1/Helpers/Codex Helper.app/Contents/MacOS/Codex Helper"),
        Some("/Applications/ChatGPT.app")
    );
    assert_eq!(outermost_app("/usr/local/bin/leko-nmh"), None);
    assert_eq!(outermost_app("/Users/me/Foo.app Support/tool"), None);
    let lookup = chain(&[(300, 200, Some(codex)), (200, 1, Some(codex))]);
    let parent = find_browser(300, &lookup);
    assert_eq!(parent.as_deref(), Some(codex));
    let reply = handle(&serde_json::to_vec(&beat(4)).unwrap(), &origin_args(), parent.as_deref(), 7000, &dir);
    assert_eq!(reply, json!({"ok": true, "seq": 4}));
    match read_heartbeat(&dir, codex) {
        JsonRead::Ok(record) => assert_eq!((record.bundle_id.as_str(), record.seq, record.received_at_ms), (codex, 4, 7000)),
        other => panic!("the unlisted browser's heartbeat is missing: {other:?}"),
    }

    // A parent that is not inside a .app, and a process tree that ends, record nothing.
    let no_app = chain(&[(60, 50, None), (50, 1, None)]);
    assert_eq!(find_browser(60, &no_app), None);
    let before: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|entry| entry.file_name()).collect();
    assert_eq!(handle(&serde_json::to_vec(&beat(5)).unwrap(), &origin_args(), None, 8000, &dir)["ok"], json!(false));

    // Bad ids never name a file: the walk rejects them and the writer refuses them too.
    let long_id = format!("com.{}", "a".repeat(160));
    let boundary_id = format!("com.{}", "a".repeat(151));
    for bad in ["../evil", "com/evil", "a..b", "", ".hidden", "com.evil\u{0}x", "com evil", "com.évil", long_id.as_str()] {
        assert_eq!(find_browser(9, &chain(&[(9, 1, Some(bad))])), None, "{bad:?} must not be accepted");
        let reply = handle(&serde_json::to_vec(&beat(6)).unwrap(), &origin_args(), Some(bad), 9000, &dir);
        assert_eq!(reply["ok"], json!(false), "{bad:?}");
    }
    assert_eq!(find_browser(9, &chain(&[(9, 1, Some(boundary_id.as_str()))])).as_deref(), Some(boundary_id.as_str()));
    let after: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|entry| entry.file_name()).collect();
    assert_eq!(before, after, "nothing was written for rejected parents");
    assert!(!support.path().join("evil.json").exists() && !dir.join("evil.json").exists());
    assert!(std::fs::read_dir(support.path()).unwrap().flatten().all(|entry| entry.file_name() == "browser-heartbeats"));
}
