//! The nsfw and streaming packs start off, work like any other pack, and arm the guard only
//! when they or another website rule are on.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use leko_cli::browser_guard::guard_arming::armed_for_targets;
use leko_core::models::Target;
use leko_core::store::load;
use serde_json::Value;

const AT: &str = "2026-01-01T00:00:00Z";

fn on(store: &Path, args: &[&str]) -> (i32, String, String) {
    let unlock = leko_cli::commands::proofs::UNLOCK_COMMANDS.contains(&leko_cli::arguments::current_command(args[0]).as_str());
    let mut all = vec![args[0], "--store", store.to_str().unwrap()];
    if !unlock {
        all.extend(["--at", AT]);
    }
    all.extend_from_slice(&args[1..]);
    let raw: Vec<OsString> = all.iter().map(OsString::from).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = leko_cli::run(&raw, &mut out, &mut err);
    (code, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
}

fn temp_dir(label: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("leko-cli-zero-{}-{}", std::process::id(), label));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn pack_on(path: &Path, id: &str) -> bool {
    let (code, out, _) = on(path, &["list-packs", "--json"]);
    assert_eq!(code, 0);
    let items: Vec<Value> = serde_json::from_str(&out).unwrap();
    items.iter().find(|item| item["id"] == id).unwrap_or_else(|| panic!("{id} is not listed"))["enabled"].as_bool().unwrap()
}

#[test]
fn nsfw_and_streaming_start_off_and_turn_on_and_off_by_cli() {
    let dir = temp_dir("packs");
    let path = dir.join("rules.json");
    for id in ["nsfw", "streaming"] {
        assert!(!pack_on(&path, id), "{id} starts off on a fresh install");
        let (code, out, err) = on(&path, &["enable-pack", "--id", id]);
        assert_eq!(code, 0, "{err}");
        assert!(out.starts_with("Turned on the"), "{out}");
        assert!(pack_on(&path, id));
        let (code, out, _) = on(&path, &["enable-pack", "--id", id]);
        assert_eq!((code, out.trim()), (0, "That pack is already on."));
        let rules = load(&path).unwrap().rules;
        assert_eq!(rules.iter().filter(|rule| rule.id == format!("pack-{id}")).count(), 1, "no duplicate pack rule");
        let (code, out, err) = on(&path, &["disable-pack", "--id", id]);
        assert_eq!(code, 0, "{err}");
        assert!(out.starts_with("Turned off the"), "{out}");
        assert!(!pack_on(&path, id));
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn zero_rules_disarm_the_guard_and_an_enabled_nsfw_pack_arms_it() {
    let dir = temp_dir("arming");
    let path = dir.join("rules.json");
    let enforced = |path: &Path| -> bool {
        let Ok(store) = load(path) else { return false };
        let targets: Vec<&Target> = store.rules.iter().filter(|rule| rule.enabled).map(|rule| &rule.target).collect();
        armed_for_targets(&targets)
    };
    assert!(!armed_for_targets(&[]), "zero rules leave the guard off");
    assert!(!enforced(&path), "a fresh install has the guard off");
    on(&path, &["enable-pack", "--id", "nsfw"]);
    assert!(enforced(&path), "the nsfw pack arms the guard");
    on(&path, &["disable-pack", "--id", "nsfw"]);
    assert!(!enforced(&path), "with the pack off again the guard is off");
    on(&path, &["enable-pack", "--id", "streaming"]);
    assert!(enforced(&path), "the streaming pack arms the guard");
    fs::remove_dir_all(dir).unwrap();
}
