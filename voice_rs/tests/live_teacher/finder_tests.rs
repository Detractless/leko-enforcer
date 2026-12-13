//! Finding the CLI: one lookup per session, on and off by file, and the folders searched.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use leko_voice::teacher::settings::{self, Loaded, Settings};
use leko_voice::teacher::{cli_finder, lookups, policy, restart};

use crate::harness::{Lab, UNSUPPORTED};

/// The settings a `teacher.toml` with this text gives.
fn load(dir: &Path, text: &str) -> Settings {
    let path = dir.join("settings-probe.toml");
    std::fs::write(&path, text).unwrap();
    let table = settings::read_file(&path).unwrap();
    settings::resolve(policy::compiled(), table.as_ref()).unwrap()
}

fn tool_in(dir: &Path, name: &str, mode: u32) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, "#!/bin/sh\nexit 0\n").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
    path
}

pub fn no_cli_no_process_one_lookup() {
    let mut lab = Lab::new();
    lab.toml("command = \"/nowhere/at/all\"");
    for text in [UNSUPPORTED, "what is the capital of Spain", "hello there", "is youtube blocked"] {
        let said = lab.say(text);
        assert!(!said.is_empty(), "{text:?} still gets the local fallback");
    }
    assert_eq!(lab.calls(), 0, "no process was started");
    assert_eq!(lookups(lab.dir()), 1, "one lookup for four turns");
    lab.toml("command = \"/nowhere/at/all/again\"");
    lab.say("what is the capital of Italy");
    assert_eq!(lookups(lab.dir()), 2, "a changed teacher.toml looks again");
    lab.say("what is the capital of Peru");
    assert_eq!(lookups(lab.dir()), 2);
    restart(lab.dir());
    lab.say("what is the capital of Chile");
    assert_eq!(lookups(lab.dir()), 1, "a restart is a new session with its own lookup");
    assert_eq!(lab.calls(), 0);
}

pub fn found_cli_on_and_enabled_false_off() {
    let mut lab = Lab::new();
    let said = lab.say(UNSUPPORTED);
    assert!(said.starts_with("It's "), "{said:?}");
    assert_eq!(lab.calls(), 1, "a found CLI is asked once");
    lab.toml("enabled = false");
    let other = lab.say("what is the capital of Spain");
    assert!(!other.starts_with("It's "), "{other:?} is the local fallback");
    assert_eq!(lab.calls(), 1, "enabled = false starts no process");
    assert!(matches!(leko_voice::teacher::live_state::session::of(lab.dir()).settings(), Loaded::Off(_)));
    lab.toml("enabled = true");
    lab.say("what is the capital of Italy");
    assert_eq!(lab.calls(), 2, "turned on again by the file");
}

pub fn cli_found_in_user_folders_with_launch_agent_path() {
    let lab = Lab::new();
    let root = lab.dir().join("find");
    let (one, two, three) = (root.join("one"), root.join("two"), root.join("three"));
    let (a, b, c) = (tool_in(&one, "tcli", 0o755), tool_in(&two, "tcli", 0o755), tool_in(&three, "tcli", 0o755));
    let dirs = format!("search_dirs = [\"{}\", \"{}\"]\npath = \"{}\"\n", one.display(), two.display(), three.display());
    let found = |text: &str| cli_finder::find(&load(&root, text));

    // An absolute command wins over every folder, and has no fallback.
    assert_eq!(found(&format!("command = \"{}\"\n{dirs}", b.display())), Some(b.clone()));
    assert_eq!(found(&format!("command = \"{}/gone\"\n{dirs}", one.display())), None);
    // A bare name goes through the folders in order, then the search path.
    assert_eq!(found(&format!("command = \"tcli\"\n{dirs}")), Some(a.clone()));
    std::fs::remove_file(&a).unwrap();
    assert_eq!(found(&format!("command = \"tcli\"\n{dirs}")), Some(b.clone()));
    std::fs::remove_file(&b).unwrap();
    assert_eq!(found(&format!("command = \"tcli\"\n{dirs}")), Some(c.clone()));
    // A folder, a file that cannot run and a missing file are not found.
    std::fs::remove_file(&c).unwrap();
    std::fs::create_dir_all(three.join("tcli")).unwrap();
    assert_eq!(found(&format!("command = \"tcli\"\n{dirs}")), None, "a folder is not a CLI");
    std::fs::remove_dir(three.join("tcli")).unwrap();
    let plain = tool_in(&three, "tcli", 0o644);
    assert_eq!(found(&format!("command = \"tcli\"\n{dirs}")), None, "a file with no execute bit is not a CLI");
    assert_eq!(found(&format!("command = \"{}\"\n{dirs}", plain.display())), None);

    // The shipped folders are looked in with the launch agent path: a home folder tool is found
    // when the search path holds only the system folders.
    let home = root.join("home");
    let own = tool_in(&home.join(".local/bin"), "tcli", 0o755);
    let before = std::env::var_os("HOME");
    std::env::set_var("HOME", &home);
    let settings = load(&root, "command = \"tcli\"\npath = \"/usr/bin:/bin\"\n");
    let launch = cli_finder::find(&settings);
    let child_path = cli_finder::path_value(&settings);
    match before {
        Some(value) => std::env::set_var("HOME", value),
        None => std::env::remove_var("HOME"),
    }
    assert_eq!(launch, Some(own), "~/.local/bin is searched without the user's shell path");
    assert_eq!(child_path, format!("{}:{}:{}:{}:/usr/bin:/bin", home.join(".local/bin").display(), "/opt/homebrew/bin", "/usr/local/bin", home.join(".bun/bin").display()));
}
