use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use leko_core::models::{Seal, Target};
use leko_core::store::{load, NativeStore};
use serde_json::Value;

const AT: &str = "2026-01-01T00:00:00Z";

fn call(args: &[&str]) -> (i32, String, String) {
    let raw: Vec<OsString> = args.iter().map(OsString::from).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = leko_cli::run(&raw, &mut out, &mut err);
    (code, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
}

/// Every in-process call names its store, so the live rules file is never touched.
fn on(store: &Path, args: &[&str]) -> (i32, String, String) {
    let mut all = vec![args[0], "--store", store.to_str().unwrap(), "--at", AT];
    all.extend_from_slice(&args[1..]);
    call(&all)
}

fn temp_dir(label: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("leko-cli-packs-{}-{}", std::process::id(), label));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn set_seal(path: &Path, rule_id: &str, seal: Seal) {
    let mut store = load(path).unwrap();
    store.rules.iter_mut().find(|rule| rule.id == rule_id).unwrap().seal = seal;
    leko_core::store::save(path, &store).unwrap();
}

fn pack_state(path: &Path) -> Vec<(String, bool)> {
    let (code, out, _) = on(path, &["list-packs", "--json"]);
    assert_eq!(code, 0);
    let items: Vec<Value> = serde_json::from_str(&out).unwrap();
    items.iter().map(|item| (item["id"].as_str().unwrap().to_string(), item["enabled"].as_bool().unwrap())).collect()
}

fn enabled(path: &Path) -> Vec<String> {
    pack_state(path).into_iter().filter(|(_, on)| *on).map(|(id, _)| id).collect()
}

fn refused_unchanged(path: &Path, args: &[&str], code: i32, needle: &str) {
    let before = fs::read(path).unwrap();
    let (got, out, err) = on(path, args);
    assert_eq!(got, code, "{args:?} out={out} err={err}");
    assert!(err.contains(needle), "{args:?} stderr was {err}");
    assert_eq!(fs::read(path).unwrap(), before, "{args:?} changed the file");
}

#[test]
fn pack_commands_obey_seals_refuse_hard_safety_and_report_errors() {
    let dir = temp_dir("main");
    let path = dir.join("rules.json");

    let state = pack_state(&path);
    assert_eq!(state.len(), 15, "all 15 packs are listed even with no rules file");
    assert!(state.iter().all(|(_, on)| !on), "every pack starts off");
    assert!(!state.iter().any(|(id, _)| id == "nsfw" || id == "streaming"));

    let (code, out, _) = on(&path, &["enable-pack", "--id", "social_media"]);
    assert_eq!((code, out.trim()), (0, "Turned on the social media pack."));
    let store = load(&path).unwrap();
    assert_eq!(store.rules.len(), 1);
    assert_eq!(store.rules[0].id, "pack-social_media");
    assert_eq!(store.rules[0].target, Target::TopicDetectedWebsites { topics: vec![], policy_packs: vec!["social_media".into()] });
    let (code, out, _) = on(&path, &["enable-pack", "--id", "social_media"]);
    assert_eq!((code, out.trim()), (0, "That pack is already on."));
    let (_, text, _) = on(&path, &["list-packs"]);
    assert!(text.contains("- social_media [On] social media (block pack)"), "{text}");
    assert!(text.contains("- ai_chatbots [Off] AI chatbot (block pack)"), "{text}");

    for id in ["nsfw", "streaming"] {
        refused_unchanged(&path, &["enable-pack", "--id", id], 1, "always stays on");
        refused_unchanged(&path, &["disable-pack", "--id", id], 1, "always stays on");
    }
    refused_unchanged(&path, &["enable-pack", "--id", "short_video"], 1, "No pack has the id short_video");
    refused_unchanged(&path, &["disable-pack", "--id", "gaming"], 1, "No pack has the id gaming");
    refused_unchanged(&path, &["enable-pack"], 2, "Usage: leko enable-pack --id ID");
    refused_unchanged(&path, &["disable-pack", "--id", " "], 2, "Usage: leko disable-pack --id ID");
    refused_unchanged(&path, &["list-packs", "extra"], 2, "Usage: leko list-packs");
    refused_unchanged(&path, &["enable-pack", "--id", "games", "--bogus", "x"], 2, "Unknown flag --bogus.");

    set_seal(&path, "pack-social_media", Seal::CountdownSeal { wait_seconds: 3600, unseal_requested_at: None });
    refused_unchanged(&path, &["disable-pack", "--id", "social_media"], 1, "The seal on the social media pack blocks this change.");
    refused_unchanged(&path, &["enable-pack", "--id", "email"], 1, "The seal on the social media pack blocks this change.");
    let (code, out, _) = on(&path, &["enable-pack", "--id", "news"]);
    assert_eq!((code, out.trim()), (0, "Turned on the news pack."), "news does not exempt social media");
    let (code, out, _) = on(&path, &["disable-pack", "--id", "news"]);
    assert_eq!((code, out.trim()), (0, "Turned off the news pack."), "turning an allow pack off is instant");

    on(&path, &["enable-pack", "--id", "games"]);
    set_seal(&path, "pack-games", Seal::QueuedDelaySeal { delay_seconds: 3600, pending_edits: vec![] });
    let (code, out, _) = on(&path, &["disable-pack", "--id", "games"]);
    assert_eq!(code, 0);
    assert!(out.starts_with("Edit queued"), "{out}");
    let store = load(&path).unwrap();
    let games = store.rules.iter().find(|rule| rule.id == "pack-games").unwrap();
    assert!(games.enabled, "a queued change is not applied yet");
    let Seal::QueuedDelaySeal { pending_edits, .. } = &games.seal else { panic!("seal changed") };
    assert_eq!(pending_edits.len(), 1);
    assert_eq!(enabled(&path), vec!["games".to_string(), "social_media".to_string()]);

    set_seal(&path, "pack-games", Seal::NoSeal);
    let (code, out, _) = on(&path, &["disable-pack", "--id", "games", "--json"]);
    assert_eq!(code, 0);
    assert!(out.contains("Turned off the gaming pack."), "{out}");
    let (code, out, _) = on(&path, &["disable-pack", "--id", "games"]);
    assert_eq!((code, out.trim()), (0, "That pack is already off."));

    fs::write(&path, "{ not json").unwrap();
    refused_unchanged(&path, &["enable-pack", "--id", "coding"], 1, "could not be read");

    // The binary with no --store writes the file the daemon reads (LEKO_RULES_PATH).
    let live = dir.join("daemon-rules.json");
    let status = Command::new(env!("CARGO_BIN_EXE_leko"))
        .args(["enable-pack", "--id", "coding", "--at", AT])
        .env("LEKO_RULES_PATH", &live)
        .status()
        .unwrap();
    assert!(status.success());
    let store: NativeStore = load(&live).unwrap();
    assert_eq!(store.rules[0].id, "pack-coding");
    let _ = fs::remove_dir_all(&dir);
}
