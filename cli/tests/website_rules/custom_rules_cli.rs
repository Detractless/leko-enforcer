use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use leko_core::models::{Pass, Penalty, QueuedEdit, Schedule, Seal, Target, TypingMode};
use leko_core::store::{load, NativeStore};
use leko_core::TechnologyManagementRule;
use serde_json::{json, Value};

const AT: &str = "2026-01-01T00:00:00Z";

fn call(args: &[&str]) -> (i32, String, String) {
    let raw: Vec<OsString> = args.iter().map(OsString::from).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = leko_cli::run(&raw, &mut out, &mut err);
    (code, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
}

/// Every in-process call names its store, so the live rules file is never touched.
/// Unlock commands take no `--at`; they run on a scripted clock that starts at AT with no typed answers.
fn on(store: &Path, args: &[&str]) -> (i32, String, String) {
    let unlock = leko_cli::commands::proofs::UNLOCK_COMMANDS.contains(&leko_cli::arguments::current_command(args[0]).as_str());
    let mut all = vec![args[0], "--store", store.to_str().unwrap()];
    if !unlock {
        all.extend(["--at", AT]);
    }
    all.extend_from_slice(&args[1..]);
    if !unlock {
        return call(&all);
    }
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = leko_cli::commands::proofs::run_scripted(&all, &[], AT, &mut out, &mut err);
    (code, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
}

fn temp_dir(label: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("leko-cli-custom-{}-{}", std::process::id(), label));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn rule(id: &str, target: Target, enabled: bool, seal: Seal) -> TechnologyManagementRule {
    let (schedule, penalty, pass) = (Schedule::default(), Some(Penalty::ForceClosePenalty), Pass::default());
    let stamp = "2025-12-01T00:00:00Z".to_string();
    TechnologyManagementRule { id: id.into(), name: id.into(), enabled, target, schedule, penalty, pass, seal, created_at: stamp.clone(), updated_at: stamp }
}

fn custom_with(id: &str, text: &str, yes: Option<&str>, no: Option<&str>, enabled: bool, seal: Seal) -> TechnologyManagementRule {
    let (yes_description, no_description) = (yes.map(String::from), no.map(String::from));
    rule(id, Target::CustomWebsiteRule { text: text.into(), yes_description, no_description }, enabled, seal)
}

fn custom(id: &str, text: &str, enabled: bool, seal: Seal) -> TechnologyManagementRule {
    custom_with(id, text, None, None, enabled, seal)
}

fn app_block(id: &str) -> TechnologyManagementRule {
    let edit = QueuedEdit { key: "name".into(), value: "x".into(), requested_at: "2025-12-02T00:00:00Z".into(), cancelled: true };
    let seal = Seal::QueuedDelaySeal { delay_seconds: 60, pending_edits: vec![edit] };
    rule(id, Target::SpecificApps { apps: vec!["notes".to_string()] }, true, seal)
}

fn write_store(path: &Path, rules: Vec<TechnologyManagementRule>) {
    leko_core::store::save(path, &NativeStore { version: 1, rules }).unwrap();
}

fn queued() -> Seal { Seal::QueuedDelaySeal { delay_seconds: 3600, pending_edits: vec![] } }
fn countdown() -> Seal { Seal::CountdownSeal { wait_seconds: 3600, unseal_requested_at: None } }
fn typing() -> Seal { Seal::TypingSeal { mode: TypingMode::ExactText, length: 20 } }

fn json_rules(path: &Path) -> Vec<Value> {
    let value: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    value["rules"].as_array().unwrap().clone()
}

fn ids(path: &Path) -> Vec<String> {
    load(path).unwrap().rules.into_iter().map(|rule| rule.id).collect()
}

#[test]
fn add_custom_rule_saves_one_enabled_rule_with_optional_descriptions() {
    let dir = temp_dir("add");
    let store = dir.join("rules.json");
    let text = "Block \"news\" pages\nthat mention 'markets' \u{1F389}";
    let (code, out, err) = on(&store, &["add-custom-rule", "--text", text, "--yes-desc", "A news page"]);
    assert_eq!((code, err.as_str()), (0, ""), "{}", out);
    let saved = load(&store).unwrap();
    assert_eq!(saved.rules.len(), 1);
    let first = &saved.rules[0];
    assert_eq!(out, format!("Added custom rule {}.\n", first.id));
    assert!(first.enabled);
    assert_eq!(first.target, custom_with("", text, Some("A news page"), None, true, Seal::NoSeal).target);
    assert_eq!((&first.schedule, &first.penalty), (&Schedule::default(), &Some(Penalty::ForceClosePenalty)));
    assert_eq!((first.pass.clone(), first.seal.clone()), (Pass::default(), Seal::NoSeal));
    assert_eq!(first.created_at, "2026-01-01T00:00:00+00:00");
    first.validate().unwrap();
    assert!(json_rules(&store)[0]["target"].get("no_description").is_none(), "no empty description");
    let (code, out, _) = on(&store, &["add-custom-rule", "--text", "No short videos", "--no-desc", "Not short", "--id", "shorts", "--json"]);
    assert_eq!(code, 0);
    assert_eq!(serde_json::from_str::<Value>(&out).unwrap()["message"], "Added custom rule shorts.");
    let (code, out, _) = on(&store, &["add-custom-rule", "--text", "Only docs", "--name", "Deep Work!"]);
    assert_eq!((code, out.as_str()), (0, "Added custom rule rule-002.\n"));
    let saved = load(&store).unwrap();
    assert_eq!(saved.rules[1].target, custom_with("", "No short videos", None, Some("Not short"), true, Seal::NoSeal).target);
    assert_eq!(saved.rules[2].name, "Deep Work!");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn list_custom_rules_shows_only_custom_rules_in_file_order() {
    let dir = temp_dir("list");
    let store = dir.join("rules.json");
    let (code, out, err) = on(&store, &["list-custom-rules"]);
    assert_eq!((code, out.as_str(), err.as_str()), (0, "No custom website rules.\n", ""));
    assert_eq!(on(&store, &["list-custom-rules", "--json"]).1, "[]\n");
    assert!(!store.exists(), "listing must not create the file");
    write_store(&store, vec![app_block("apps-only")]);
    assert_eq!(on(&store, &["list-custom-rules"]).1, "No custom website rules.\n");
    let second = custom_with("second", "Two\nlines", None, Some("Fine"), false, Seal::NoSeal);
    let first = custom_with("first", "First rule", Some("Bad"), None, true, Seal::NoSeal);
    write_store(&store, vec![second, app_block("apps"), first]);
    let (code, out, err) = on(&store, &["list-custom-rules"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(out, "- second [Off] Two\\nlines\n    No: Fine\n- first [On] First rule\n    Yes: Bad\n");
    let items: Value = serde_json::from_str(&on(&store, &["list-custom-rules", "--json"]).1).unwrap();
    assert_eq!(items, json!([
        {"id": "second", "enabled": false, "text": "Two\nlines", "no_description": "Fine"},
        {"id": "first", "enabled": true, "text": "First rule", "yes_description": "Bad"},
    ]));
    let empty = dir.join("empty.json");
    fs::write(&empty, b"").unwrap();
    let (code, out, err) = on(&empty, &["list-custom-rules"]);
    assert_eq!((code, out.as_str()), (0, "No custom website rules.\n"));
    assert!(err.contains("is empty") && err.lines().count() == 1, "{}", err);
    assert_eq!(fs::read(&empty).unwrap(), b"");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn toggle_custom_rule_turns_on_at_once_and_obeys_the_seal_turning_off() {
    let dir = temp_dir("toggle");
    let off = dir.join("off.json");
    write_store(&off, vec![custom("c", "Text", false, countdown())]);
    let (code, out, _) = on(&off, &["toggle-custom-rule", "--id", "c"]);
    assert_eq!((code, out.as_str()), (0, "Turned on custom rule c.\n"));
    assert!(load(&off).unwrap().rules[0].enabled, "turning on is a tighten and never waits on the seal");
    // A typing seal with no typed answer (a closed stdin) is refused; no flag can claim the proof.
    let cases = [("none", Seal::NoSeal, 0), ("countdown", countdown(), 1), ("typing", typing(), 1), ("queued", queued(), 0)];
    for (label, seal, expect) in cases {
        let (mine, theirs) = (dir.join(format!("{}-toggle.json", label)), dir.join(format!("{}-edit.json", label)));
        write_store(&mine, vec![custom("c", "Text", true, seal.clone())]);
        write_store(&theirs, vec![custom("c", "Text", true, seal)]);
        let before = fs::read(&mine).unwrap();
        let toggle = ["toggle-custom-rule", "--id", "c"];
        let pause = ["edit-rule", "--id", "c", "--field", "enabled", "--value", "false"];
        let (code, _, err) = on(&mine, &toggle);
        assert_eq!(code, expect, "{}: {}", label, err);
        assert_eq!(on(&theirs, &pause).0, expect, "{}", label);
        assert_eq!(load(&mine).unwrap(), load(&theirs).unwrap(), "{} matches edit-rule pause", label);
        if expect == 1 {
            assert!(err.to_lowercase().contains("nothing was changed"), "{}: {}", label, err);
            assert_eq!(fs::read(&mine).unwrap(), before, "{}", label);
        }
    }
    let queued_rule = &load(&dir.join("queued-toggle.json")).unwrap().rules[0];
    assert!(queued_rule.enabled, "a queued turn-off waits for the delay");
    assert!(matches!(&queued_rule.seal, Seal::QueuedDelaySeal { pending_edits, .. } if pending_edits.len() == 1 && pending_edits[0].key == "enabled"));
    assert!(!load(&dir.join("none-toggle.json")).unwrap().rules[0].enabled);
    write_store(&off, vec![custom("c", "Text", true, countdown())]);
    let before = fs::read(&off).unwrap();
    let (code, _, err) = on(&off, &["toggle-custom-rule", "--id", "c", "--direction", "tighten"]);
    assert_eq!(code, 2, "toggle takes no direction flag: {}", err);
    assert_eq!(fs::read(&off).unwrap(), before);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn remove_custom_rule_obeys_the_seal_and_never_deletes_other_rule_kinds() {
    let dir = temp_dir("remove");
    let store = dir.join("rules.json");
    write_store(&store, vec![app_block("apps"), custom("free", "A", true, Seal::NoSeal),
        custom("held", "B", true, countdown()), custom("slow", "C", false, queued())]);
    let (code, out, _) = on(&store, &["remove-custom-rule", "--id", "free"]);
    assert_eq!((code, out.as_str()), (0, "Removed custom rule free.\n"));
    let before = fs::read(&store).unwrap();
    let other_kind = "The rule apps is not a custom website rule. Nothing was changed.\n";
    for (command, id, message) in [("remove-custom-rule", "held", "The seal blocks this change. Nothing was changed.\n"),
        ("remove-custom-rule", "apps", other_kind), ("toggle-custom-rule", "apps", other_kind)] {
        let (code, out, err) = on(&store, &[command, "--id", id]);
        assert_eq!((code, out.as_str(), err.as_str()), (1, "", message));
        assert_eq!(fs::read(&store).unwrap(), before, "{} {}", command, id);
    }
    let held = dir.join("held.json");
    write_store(&held, vec![custom("held", "B", true, countdown())]);
    assert_eq!(on(&held, &["delete-rule", "--id", "held"]).0, 1, "delete-rule blocks the same seal");
    let (code, out, _) = on(&store, &["remove-custom-rule", "--id", "slow"]);
    assert!(code == 0 && out.starts_with("Edit queued"), "{}", out);
    assert!(ids(&store).contains(&"slow".to_string()), "queued, not removed yet");
    // A due queued edit lands only through the enforcement loop's apply step, never by a later command.
    let mut saved = load(&store).unwrap();
    let later = leko_core::clock::Moment::parse("2026-01-01T02:00:00Z", chrono_tz::UTC).unwrap();
    let applied = leko_core::domain::apply_due_queued_edits(&mut saved.rules, &later, "2026-01-01T02:00:00Z");
    assert_eq!(applied.len(), 1);
    let left: Vec<String> = saved.rules.iter().map(|rule| rule.id.clone()).collect();
    assert_eq!(left, vec!["apps", "held"]);
    fs::remove_dir_all(dir).unwrap();
}

fn leko(dir: &Path, envs: &[(&str, &Path)], args: &[&str]) -> std::process::Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_leko"));
    command.args(args).current_dir(dir).env("HOME", dir.join("home"));
    command.env_remove("LEKO_RULES_PATH").env_remove("LEKO_PILL_CONFIG_DIR");
    command.envs(envs.iter().copied());
    let output = command.output().unwrap();
    assert!(output.status.success(), "{:?}: {}", args, String::from_utf8_lossy(&output.stderr));
    output
}

#[test]
fn custom_rule_commands_default_to_the_daemon_rules_file() {
    let dir = temp_dir("default");
    let (home_config, config, elsewhere) = (dir.join("home/Library/Application Support/Leko"), dir.join("config"), dir.join("elsewhere"));
    for folder in [&home_config, &config, &elsewhere] {
        fs::create_dir_all(folder).unwrap();
    }
    leko(&dir, &[], &["add-custom-rule", "--text", "home default"]);
    assert_eq!(leko_core::store::rules_path_in(&home_config), home_config.join("rules.json"));
    assert_eq!(ids(&home_config.join("rules.json")), vec!["rule-001"]);
    leko(&dir, &[("LEKO_PILL_CONFIG_DIR", &config)], &["add-custom-rule", "--text", "config folder"]);
    assert_eq!(ids(&config.join("rules.json")), vec!["rule-001"]);
    let settings = json!({ "store_path": elsewhere.join("store.json") });
    fs::write(config.join("leko-settings.json"), settings.to_string()).unwrap();
    assert_eq!(leko_core::store::rules_path_in(&config), elsewhere.join("store.json"));
    leko(&dir, &[("LEKO_PILL_CONFIG_DIR", &config)], &["add-custom-rule", "--text", "settings store"]);
    assert_eq!(ids(&elsewhere.join("store.json")), vec!["rule-001"]);
    let env_file = dir.join("env-rules.json");
    let env_path: &[(&str, &Path)] = &[("LEKO_RULES_PATH", &env_file)];
    leko(&dir, &[("LEKO_RULES_PATH", &env_file), ("LEKO_PILL_CONFIG_DIR", &config)], &["add-custom-rule", "--text", "env path"]);
    assert_eq!(ids(&env_file), vec!["rule-001"]);
    assert_eq!(String::from_utf8_lossy(&leko(&dir, env_path, &["list-custom-rules"]).stdout), "- rule-001 [On] env path\n");
    let flag_file = dir.join("flag.json");
    leko(&dir, env_path, &["add-custom-rule", "--store", flag_file.to_str().unwrap(), "--text", "flag wins"]);
    assert_eq!((ids(&flag_file), ids(&env_file)), (vec!["rule-001".to_string()], vec!["rule-001".to_string()]));
    for (envs, id) in [(&[][..], "rule-001"), (env_path, "rule-001")] {
        leko(&dir, envs, &["toggle-custom-rule", "--id", id]);
        leko(&dir, envs, &["remove-custom-rule", "--id", id]);
    }
    assert!(ids(&home_config.join("rules.json")).is_empty() && ids(&env_file).is_empty());
    assert!(!dir.join("leko-rules.json").exists(), "the old cwd default must not be used");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn custom_rule_commands_report_bad_arguments_on_stderr_and_change_nothing() {
    let dir = temp_dir("bad");
    let store = dir.join("rules.json");
    write_store(&store, vec![custom("c", "Text", true, Seal::NoSeal), app_block("apps")]);
    let before = fs::read(&store).unwrap();
    let usage_cases: &[&[&str]] = &[
        &["add-custom-rule"], &["add-custom-rule", "--text", ""], &["add-custom-rule", "--text", "   "],
        &["add-custom-rule", "--text", "x", "--yes-desc", " "], &["add-custom-rule", "--text", "x", "--color", "red"],
        &["add-custom-rule", "--text", "x", "extra"], &["toggle-custom-rule"], &["remove-custom-rule", "--id", " "],
        &["toggle-custom-rule", "--id", "c", "--direction", "pause"], &["list-custom-rules", "--text", "x"],
    ];
    for args in usage_cases {
        let (code, out, err) = on(&store, args);
        assert_eq!((code, out.as_str()), (2, ""), "{:?}", args);
        assert!(err.contains("Usage: leko ") && err.lines().count() == 1, "{:?} {}", args, err);
    }
    let (code, out, err) = call(&["add-custom-rule", "--store", store.to_str().unwrap(), "--text"]);
    assert_eq!((code, out.as_str(), err.lines().count()), (2, "", 1), "{}", err);
    for command in ["toggle-custom-rule", "remove-custom-rule"] {
        let (code, out, err) = on(&store, &[command, "--id", "missing"]);
        assert_eq!((code, out.as_str(), err.as_str()), (1, "", "No rule has the id missing.\n"));
    }
    let (code, out, err) = call(&["add-custom-rule", "--store", store.to_str().unwrap(), "--text", "x", "--at", "soon"]);
    assert_eq!((code, out.as_str(), err.lines().count()), (1, "", 1));
    assert_eq!(fs::read(&store).unwrap(), before);
    let names: Vec<_> = fs::read_dir(&dir).unwrap().map(|entry| entry.unwrap().file_name()).collect();
    assert_eq!(names, vec![OsString::from("rules.json")], "no temp file is left behind");
    let (code, _, err) = on(&store, &["list-custom-rules"]);
    assert_eq!((code, err.as_str()), (0, ""), "results go to stdout only");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn repeating_custom_rule_commands_is_safe_and_explained() {
    let dir = temp_dir("repeat");
    let store = dir.join("rules.json");
    assert_eq!(on(&store, &["add-custom-rule", "--text", "No gossip", "--name", "Focus"]).0, 0);
    let before = fs::read(&store).unwrap();
    for text in ["No gossip", "  No gossip \n"] {
        let (code, out, err) = on(&store, &["add-custom-rule", "--text", text]);
        assert_eq!((code, out.as_str(), err.as_str()), (1, "", "That rule already exists as rule-001.\n"));
    }
    let (code, _, err) = on(&store, &["add-custom-rule", "--text", "Other", "--id", "rule-001"]);
    assert_eq!((code, err.as_str()), (1, "A rule with the id rule-001 already exists.\n"));
    assert_eq!(fs::read(&store).unwrap(), before, "a repeat saves nothing");
    assert_eq!(on(&store, &["add-custom-rule", "--text", "No sports", "--name", "Focus"]).1, "Added custom rule rule-002.\n");
    assert_eq!(ids(&store), vec!["rule-001", "rule-002"]);
    assert_eq!(on(&store, &["toggle-custom-rule", "--id", "rule-001"]).1, "Turned off custom rule rule-001.\n");
    assert_eq!(on(&store, &["toggle-custom-rule", "--id", "rule-001"]).1, "Turned on custom rule rule-001.\n");
    assert_eq!(on(&store, &["remove-custom-rule", "--id", "rule-001"]).1, "Removed custom rule rule-001.\n");
    let (code, _, err) = on(&store, &["remove-custom-rule", "--id", "rule-001"]);
    assert_eq!((code, err.as_str()), (1, "No rule has the id rule-001.\n"));
    assert_eq!(ids(&store), vec!["rule-002"]);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn custom_rule_edits_keep_the_store_safe_and_other_rules_untouched() {
    let dir = temp_dir("safe");
    let store = dir.join("rules.json");
    write_store(&store, vec![app_block("apps"), custom("c", "Text", true, Seal::NoSeal), app_block("apps-2")]);
    let others = |path: &Path| -> Vec<Value> {
        json_rules(path).into_iter().filter(|value| value["target"]["kind"] != "custom_website_rule").collect()
    };
    let kept = others(&store);
    assert_eq!(kept.len(), 2);
    for args in [&["add-custom-rule", "--text", "New"][..], &["toggle-custom-rule", "--id", "c"],
        &["toggle-custom-rule", "--id", "c"], &["remove-custom-rule", "--id", "c"]] {
        assert_eq!(on(&store, args).0, 0, "{:?}", args);
        assert_eq!(others(&store), kept, "{:?} changed another rule", args);
    }
    let before = fs::read(&store).unwrap();
    let blocker = dir.join(".rules.json.tmp");
    fs::create_dir(&blocker).unwrap();
    let (code, out, err) = on(&store, &["add-custom-rule", "--text", "Half way"]);
    assert_eq!((code, out.as_str()), (1, ""));
    assert!(err.contains("could not be saved") && err.contains("old file was kept"), "{}", err);
    assert_eq!(fs::read(&store).unwrap(), before, "a failed save leaves the old file");
    assert!(load(&store).is_ok());
    fs::remove_dir(&blocker).unwrap();
    for (bytes, word) in [(&b""[..], "empty"), (&b"{\"version\": 1, \"rules\": [ broken"[..], "could not be read")] {
        fs::write(&store, bytes).unwrap();
        for args in [&["add-custom-rule", "--text", "X"][..], &["toggle-custom-rule", "--id", "c"], &["remove-custom-rule", "--id", "c"]] {
            let (code, out, err) = on(&store, args);
            assert_eq!((code, out.as_str(), err.lines().count()), (1, "", 1), "{:?} {}", args, err);
            assert!(err.contains(word) && err.contains("Nothing was changed"), "{}", err);
            assert_eq!(fs::read(&store).unwrap(), bytes, "never overwritten");
        }
    }
    let (code, _, err) = on(&store, &["list-custom-rules"]);
    assert_eq!((code, err.lines().count()), (1, 1), "a corrupt file is reported, not listed as empty");
    fs::remove_dir_all(dir).unwrap();
}
