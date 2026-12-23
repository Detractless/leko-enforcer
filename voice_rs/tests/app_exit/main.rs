//! The Exit row's word on the voice side, with a stand-in `launchctl` script and a stand-in bar
//! process in a temp folder. The real `launchctl` is never run.

use leko_voice::settings_exit::app_exit::{end_bar_then_unload, BarSink, Unload, PILL_LABEL};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

/// A stand-in `launchctl` that logs its arguments and whether the bar `bar_pid` still ran, then
/// exits with `code`.
fn stand_in(dir: &Path, bar_pid: u32, code: i32) -> (PathBuf, PathBuf) {
    let (script, log) = (dir.join("launchctl"), dir.join("launchctl.log"));
    let body = format!("#!/bin/sh\nif kill -0 {bar_pid} 2>/dev/null; then alive=bar_alive; else alive=bar_gone; fi\necho \"$alive $*\" >> '{}'\nexit {code}\n", log.display());
    std::fs::write(&script, body).unwrap();
    Command::new("chmod").arg("+x").arg(&script).status().unwrap();
    (script, log)
}

/// A bar that only waits, with its input piped as the pill's is.
fn stand_in_bar() -> (Child, BarSink) {
    let mut child = Command::new("sleep").arg("30").stdin(Stdio::piped()).spawn().unwrap();
    let pipe = child.stdin.take();
    (child, Arc::new(Mutex::new(pipe)))
}

/// A hash of every file name and byte under `dir`.
fn tree_hash(dir: &Path) -> String {
    let mut names: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    names.sort();
    let mut h = Sha256::new();
    for p in names { h.update(p.file_name().unwrap().as_encoded_bytes()); h.update(std::fs::read(&p).unwrap()); }
    format!("{:x}", h.finalize())
}

fn read_log(log: &Path) -> Vec<String> {
    std::fs::read_to_string(log).unwrap_or_default().lines().map(String::from).collect()
}

#[test]
fn app_exit_unloads_only_the_pill_entry_and_leaves_the_rules_services_and_every_file_alone() {
    let dir = tempfile::tempdir().unwrap();
    let agents = dir.path().join("LaunchAgents");
    std::fs::create_dir(&agents).unwrap();
    for name in ["com.leko.daemon.plist", "com.leko.enforcer.plist", "com.leko.pill.plist"] { std::fs::write(agents.join(name), format!("<plist>{name}</plist>")).unwrap(); }
    let rules = dir.path().join("rules.json");
    std::fs::write(&rules, r#"{"rules":[{"site":"example.com"}]}"#).unwrap();
    let (before_agents, before_rules) = (tree_hash(&agents), std::fs::read(&rules).unwrap());

    let (bar, sink) = stand_in_bar();
    let pid = bar.id();
    let (script, log) = stand_in(dir.path(), pid, 0);
    let mut bar_slot = Some(bar);
    let mut err = Vec::new();
    end_bar_then_unload(&sink, &mut bar_slot, &Unload { launchctl: &script, uid: "501" }, &mut err);

    let lines = read_log(&log);
    assert_eq!(lines, [format!("bar_gone bootout gui/501/{PILL_LABEL}")], "one unload of the pill entry, run after the bar ended");
    assert!(bar_slot.is_none() && sink.lock().unwrap().is_none(), "the bar's input is closed and its process is ended");
    assert!(err.is_empty(), "a good unload says nothing");
    let text = lines.join("\n");
    assert!(!text.contains("daemon") && !text.contains("enforcer"), "no other service is named: {text}");
    assert_eq!((tree_hash(&agents), std::fs::read(&rules).unwrap()), (before_agents, before_rules), "no plist and no rules file changed");
    // The source never names the other two services.
    let src = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/settings_exit/app_exit.rs")).unwrap();
    assert!(!src.contains("com.leko.daemon") && !src.contains("com.leko.enforcer"));
}

#[test]
fn a_failed_unload_still_ends_the_app_and_says_so_in_one_line() {
    let dir = tempfile::tempdir().unwrap();
    let (bar, sink) = stand_in_bar();
    let (script, log) = stand_in(dir.path(), bar.id(), 3);
    let mut bar_slot = Some(bar);
    let mut err = Vec::new();
    end_bar_then_unload(&sink, &mut bar_slot, &Unload { launchctl: &script, uid: "501" }, &mut err);
    assert_eq!(read_log(&log).len(), 1, "the unload was tried once");
    assert!(bar_slot.is_none() && sink.lock().unwrap().is_none(), "the bar still ended");
    let said = String::from_utf8(err).unwrap();
    assert_eq!(said.lines().count(), 1, "one line: {said:?}");
    assert!(said.ends_with('\n') && said.contains("unload") && said.contains("failed"), "{said:?}");
    // A launchctl that cannot even start is the same: one line, the bar ended.
    let (bar, sink) = stand_in_bar();
    let mut bar_slot = Some(bar);
    let mut err = Vec::new();
    end_bar_then_unload(&sink, &mut bar_slot, &Unload { launchctl: &dir.path().join("missing"), uid: "501" }, &mut err);
    assert!(bar_slot.is_none());
    assert_eq!(String::from_utf8(err).unwrap().lines().count(), 1);
}

#[test]
fn exit_leaves_the_settings_file_byte_for_byte() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("pill-config.json");
    std::fs::write(&config, "{\n  \"chosenModel\": \"claude\",\n  \"muted\": true\n}\n").unwrap();
    let before = std::fs::read(&config).unwrap();
    let (bar, sink) = stand_in_bar();
    let (script, _) = stand_in(dir.path(), bar.id(), 0);
    let mut bar_slot = Some(bar);
    end_bar_then_unload(&sink, &mut bar_slot, &Unload { launchctl: &script, uid: "501" }, &mut Vec::new());
    assert_eq!(std::fs::read(&config).unwrap(), before, "pill-config.json is the same bytes");
    // The code that runs Exit has no file write in it.
    let src = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/settings_exit/app_exit.rs")).unwrap();
    assert!(!src.contains("fs::write") && !src.contains("File::create") && !src.contains("OpenOptions"));
}
