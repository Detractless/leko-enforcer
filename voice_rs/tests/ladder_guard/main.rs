//! true-ladder-pill-and-voice guards: the ladder file, core names, maeve.toml and the user
//! vocabulary doc must name the same rungs, and an older live dialogue file must still load.

mod guided_flows;
mod renamed_names;
mod spoken_answers;
mod value_flows;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use leko_voice::dialog::spec::{self, DEFAULT_SOURCE};
use serde_json::Value;

/// One rung of `docs/vocab/leko-ladder.json`.
#[derive(Clone, Debug)]
struct Rung {
    id: String,
    layer: u64,
    parent: Option<String>,
    display: String,
    rust: Option<String>,
}

fn repo_file(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join(path)
}

fn ladder_json() -> Value {
    serde_json::from_str(&std::fs::read_to_string(repo_file("docs/vocab/leko-ladder.json")).unwrap()).unwrap()
}

fn rungs() -> Vec<Rung> {
    ladder_json()["rungs"]
        .as_array()
        .expect("a rungs list")
        .iter()
        .map(|r| Rung {
            id: r["id"].as_str().expect("id").to_string(),
            layer: r["layer"].as_u64().expect("layer"),
            parent: r["parent"].as_str().map(str::to_string),
            display: r["display_name"].as_str().expect("display_name").to_string(),
            rust: r["rust"].as_str().map(str::to_string),
        })
        .collect()
}

fn by_id(rungs: &[Rung]) -> BTreeMap<String, Rung> {
    rungs.iter().map(|r| (r.id.clone(), r.clone())).collect()
}

/// AC-001: "every ladder rung is unique and sits one layer under its parent"
#[test]
fn every_ladder_rung_is_unique_and_sits_one_layer_under_its_parent() {
    let json = ladder_json();
    for rung in json["rungs"].as_array().unwrap() {
        for key in ["id", "layer", "parent", "display_name", "rust", "aliases"] {
            assert!(rung.get(key).is_some(), "rung {rung} lacks `{key}`");
        }
    }
    let all = rungs();
    let map = by_id(&all);
    assert_eq!(map.len(), all.len(), "a rung id is listed twice");
    let names: BTreeSet<&str> = all.iter().map(|r| r.display.as_str()).collect();
    assert_eq!(names.len(), all.len(), "a display name is used twice");
    let roots: Vec<&Rung> = all.iter().filter(|r| r.parent.is_none()).collect();
    assert_eq!((roots.len(), roots[0].layer), (1, 0), "one root at layer 0");
    for rung in all.iter().filter(|r| r.parent.is_some()) {
        let parent = map.get(rung.parent.as_ref().unwrap()).unwrap_or_else(|| panic!("{} has an unknown parent", rung.id));
        assert_eq!(rung.layer, parent.layer + 1, "{} must sit one layer under {}", rung.id, parent.id);
    }
    for rung in &all {
        let first = rung.display.chars().next().unwrap();
        assert!(first.is_uppercase() || first.is_ascii_digit(), "{} is not Title Case", rung.display);
    }
    println!("every ladder rung is unique and sits one layer under its parent: ok");
}

/// The (Rust name, display name) pair of every core variant that has a ladder name.
const CORE_NAMES: [(&str, &str); 41] = [
    ("Target::WholeDevice", "Whole Device"),
    ("Target::SpecificApps", "Specific Apps"),
    ("Target::AllowOnlyApps", "Allow-Only Apps"),
    ("Target::SpecificWebsites", "Specific Websites"),
    ("Target::TopicDetectedWebsites", "Topic-Detected Websites"),
    ("Target::AllowOnlyWebsites", "Allow-Only Websites"),
    ("Target::CustomWebsiteRule", "Custom Website Rule"),
    ("DeviceAction::LockScreen", "Lock Screen"),
    ("DeviceAction::Logoff", "Log Off"),
    ("DeviceAction::Restart", "Restart"),
    ("DeviceAction::Shutdown", "Shut Down"),
    ("TimeBasedSchedule::AlwaysOnSchedule", "Always On Schedule"),
    ("TimeBasedSchedule::OneTimeSchedule", "One-Time Schedule"),
    ("TimeBasedSchedule::RoutineSchedule", "Routine Schedule"),
    ("TimeBasedSchedule::PomodoroSchedule", "Pomodoro Schedule"),
    ("UsageLimit::TimeLimit", "Time Limit"),
    ("UsageLimit::SessionLimit", "Session Limit"),
    ("Penalty::ForceClosePenalty", "Force Close Penalty"),
    ("Penalty::ForceMinimize", "Force Minimize Penalty"),
    ("Pass::NoPass", "No Pass"),
    ("Pass::EarnPass", "Earn Pass"),
    ("PassRequirement::PhysicalPass", "Physical Pass"),
    ("PassRequirement::MentalPass", "Mental Pass"),
    ("PassRequirement::CountdownPass", "Countdown Pass"),
    ("PassRequirement::TypingPass", "Typing Pass"),
    ("PassRequirement::CustomVerifier", "Custom Verifier Pass"),
    ("PassRequirement::EngagementPass", "Engagement Pass"),
    ("PassLength::TimedPass", "Timed Pass"),
    ("PassLength::RestOfDayPass", "Rest-Of-Day Pass"),
    ("PassCap::LimitedPasses", "Limited Passes"),
    ("PassCap::UnlimitedPasses", "Unlimited Passes"),
    ("Seal::NoSeal", "No Seal"),
    ("Seal::CountdownSeal", "Countdown Seal"),
    ("Seal::QueuedDelaySeal", "Queued Delay Seal"),
    ("Seal::TypingSeal", "Typing Seal"),
    ("Seal::TaskSeal", "Task Seal"),
    ("Seal::EditWindowSeal", "Edit Window Seal"),
    ("Seal::ActiveScheduleSeal", "Active Schedule Seal"),
    ("Seal::PartnerPasswordSeal", "Partner Password Seal"),
    ("Seal::RestartSeal", "Restart Seal"),
    ("Seal::CustomVerifier", "Custom Verifier Seal"),
];

/// AC-003: "ladder names match core display names for every variant"
#[test]
fn ladder_names_match_core_display_names_for_every_variant() {
    let all = rungs();
    for (rust, display) in CORE_NAMES {
        let rung = all.iter().find(|r| r.rust.as_deref() == Some(rust)).unwrap_or_else(|| panic!("no rung is tied to {rust}"));
        assert_eq!(rung.display, display, "{rust} is named differently in the ladder");
    }
    let tied: Vec<&Rung> = all.iter().filter(|r| r.rust.is_some()).collect();
    assert_eq!(tied.len(), CORE_NAMES.len(), "a rung names a Rust variant that core does not list");
    println!("ladder names match core display names for every variant: ok");
}

/// The text of one option for the guard checks.
struct Opt {
    id: String,
    label: String,
    select: bool,
}

fn options_of(node: &spec::Node) -> Vec<Opt> {
    node.options
        .iter()
        .map(|o| Opt { id: o.id.clone(), label: o.label.clone(), select: o.mode == "select" && o.source.is_none() })
        .collect()
}

/// AC-004: "every option list holds true siblings with ladder labels"
#[test]
fn every_option_list_holds_true_siblings_with_ladder_labels() {
    let map = by_id(&rungs());
    let questions: BTreeMap<String, String> = ladder_json()["questions"]
        .as_object()
        .expect("a questions map")
        .iter()
        .map(|(node, rung)| (node.clone(), rung.as_str().unwrap().to_string()))
        .collect();
    let default = spec::default_spec();
    let mut checked = 0;
    for (id, node) in &default.nodes {
        // The terms question lists words Maeve can explain, which include "rule", not rule parts.
        // A node whose only options are filled from the setup (the app picker) has no fixed siblings.
        let from_setup = !node.options.is_empty() && node.options.iter().all(|o| o.source.is_some());
        // The review, edit, outcome and resume footers hold actions (Save Rule, Undo, Continue), not rule parts;
        // the usage card's chips pick a list (Websites, Apps).
        let action_footer = ["review_rule", "edit_card", "outcome_edit", "outcome_delete", "outcome_cancel", "resume_setup", "resume_edit", "usage_card"].contains(&id.as_str());
        if node.route.is_some() || node.options.is_empty() || id == "ask_term" || from_setup || action_footer {
            continue;
        }
        let ids: BTreeSet<&str> = node.options.iter().map(|o| o.id.as_str()).collect();
        if ids == BTreeSet::from(["yes", "no"]) {
            continue;
        }
        let question = questions.get(id).unwrap_or_else(|| panic!("node `{id}` has options but no rung in the ladder questions"));
        assert!(map.contains_key(question), "question rung `{question}` of `{id}` is not in the ladder");
        for option in options_of(node) {
            checked += 1;
            // Undo and Show Rules are actions on the finished rule, not ladder rungs.
            if !option.select || ["undo", "show_rules"].contains(&option.id.as_str()) {
                continue;
            }
            let rung = map.get(&option.id).unwrap_or_else(|| panic!("option `{}` of `{id}` is not a ladder rung", option.id));
            assert_eq!(rung.parent.as_deref(), Some(question.as_str()), "option `{}` of `{id}` is not a child of `{question}`", option.id);
            assert!(
                option.label.to_lowercase().contains(&rung.display.to_lowercase()),
                "label `{}` of `{id}` does not carry the ladder name `{}`",
                option.label,
                rung.display
            );
        }
    }
    assert!(checked >= 40, "only {checked} options were checked");
    println!("every option list holds true siblings with ladder labels: ok ({checked} options)");
}

/// AC-005: "no old flat label is left in the dialogue file"
#[test]
fn no_old_flat_label_is_left_in_the_dialogue_file() {
    let default = spec::default_spec();
    let flat = ["Website", "App", &["Policy", " pack"].concat(), &["Custom", " rule"].concat(), "Pomodoro", "Until turned off"];
    for (id, node) in &default.nodes {
        for option in &node.options {
            assert!(!flat.iter().any(|f| *f == option.label.as_str()), "node `{id}` still offers the old label `{}`", option.label);
        }
    }
    for (key, text) in default.texts.iter().filter(|(k, _)| k.starts_with("rules.name_")) {
        assert!(!text.trim_start().starts_with("Block"), "{key} still names rules `Block ...`: {text}");
    }
    assert!(!DEFAULT_SOURCE.contains("[node.pick_pack"), "the old pick_pack node is still in the file");
    assert!(!default.nodes.contains_key("pick_pack"));
    for old in ["ask_kind", "\"custom_rule\"", "\"policy_pack\""] {
        assert!(!DEFAULT_SOURCE.contains(old), "the old id {old} is still in the file");
    }
    println!("no old flat label is left in the dialogue file: ok");
}

/// AC-006: "user vocabulary and the ladder name the same rungs"
#[test]
fn user_vocabulary_and_the_ladder_name_the_same_rungs() {
    let text = std::fs::read_to_string(repo_file("docs/vocab/USER_VOCABULARY.md")).unwrap();
    let section = text.split("## Ladder names").nth(1).expect("a Ladder names section");
    let section = section.split("\n## ").next().unwrap();
    let all = rungs();
    let mut seen = BTreeSet::new();
    for line in section.lines().filter(|l| l.starts_with("| ") && !l.starts_with("| Layer") && !l.starts_with("| ---")) {
        let cells: Vec<&str> = line.trim_matches('|').split('|').map(str::trim).collect();
        assert_eq!(cells.len(), 3, "bad row: {line}");
        let layer: u64 = cells[0].parse().unwrap_or_else(|_| panic!("bad layer in {line}"));
        let rung = all.iter().find(|r| r.display == cells[1]).unwrap_or_else(|| panic!("`{}` is not a ladder rung", cells[1]));
        assert_eq!(rung.layer, layer, "layer of {} differs", cells[1]);
        let doc_rust = cells[2].trim_matches('`');
        let want = rung.rust.as_deref().map_or("none", |r| r.rsplit("::").next().unwrap());
        assert_eq!(doc_rust, want, "Rust name of {} differs", cells[1]);
        assert!(seen.insert(rung.id.clone()), "{} is listed twice", cells[1]);
    }
    let questions = ladder_json()["questions"].clone();
    let question_rungs: BTreeSet<&str> = questions.as_object().unwrap().values().filter_map(Value::as_str).collect();
    for rung in all.iter().filter(|r| r.layer > 0 && question_rungs.contains(r.id.as_str())) {
        assert!(seen.contains(&rung.id), "{} is asked about but missing from the doc", rung.display);
    }
    for (rust, display) in CORE_NAMES {
        assert!(section.contains(display), "{rust} ({display}) is missing from the doc");
    }
    assert!(seen.len() >= 45, "only {} rows were read", seen.len());
    println!("user vocabulary and the ladder name the same rungs: ok ({} rows)", seen.len());
}

/// A device node of the live file, edited by the user.
const EDITED_DEVICE: &str = r#"
[general]
cancel = "Okay, nothing changed."

[node.ask_device_action]
say = "What should the device do? Pick one."

[[node.ask_device_action.option]]
id = "lock_screen"
label = "Lock Screen"
mode = "select"
next = "ask_time_kind"

[[node.ask_device_action.option]]
id = "log_off"
label = "Log Off"
mode = "select"
next = "ask_time_kind"

[[node.ask_device_action.option]]
id = "restart"
label = "Restart"
mode = "select"
next = "ask_time_kind"

[[node.ask_device_action.option]]
id = "shut_down"
label = "Shut Down"
mode = "select"
next = "ask_time_kind"
"#;

/// The old flat nodes an earlier build wrote.
const OLD_NODES: &str = r#"
[node.ask_target_kind]
say = "What target should I use?"

[[node.ask_target_kind.option]]
id = "website"
label = "Website"
mode = "select"
next = "pick_site"

[[node.ask_target_kind.option]]
id = "app"
label = "App"
mode = "select"
next = "pick_app"

[[node.ask_target_kind.option]]
id = "pack"
label = "Packs"
mode = "select"
next = "pick_pack"

[[node.ask_target_kind.option]]
id = "custom"
label = "Own rule"
mode = "select"
next = "speak_custom"

[node.pick_pack]
say = "Which policy pack?"

[[node.pick_pack.option]]
id = "pack"
label = "{pack}"
mode = "select"
source = "packs"
next = "ask_schedule"
"#;

/// AC-024: "an older live dialogue file keeps its edits and takes the new ladder questions"
#[test]
fn an_older_live_dialogue_file_keeps_its_edits_and_takes_the_new_ladder_questions() {
    let default = spec::default_spec();
    let live = format!("{EDITED_DEVICE}{OLD_NODES}");
    let built = spec::build(&default, &default, Some(&live), "maeve-dialogue.toml");
    assert_eq!(built.spec.texts["general.cancel"], "Okay, nothing changed.", "a user edit to a text is kept");
    assert_eq!(built.spec.nodes["ask_device_action"].say, "What should the device do? Pick one.", "a user edit to an unchanged node is kept");

    let target = &built.spec.nodes["ask_target_kind"];
    let labels: Vec<&str> = target.options.iter().map(|o| o.label.as_str()).collect();
    assert_eq!(labels, ["Apps", "Websites", "Whole Device"], "the old ids are not merged into the new node");
    assert!(!built.spec.nodes.contains_key("pick_pack"), "the old pick_pack node is not brought back");
    assert!(built.spec.nodes.contains_key("pick_topic"));

    let about = |needle: &str| built.log.iter().filter(|l| l.contains(needle)).count();
    assert_eq!(about("ask_target_kind"), 1, "one log line for the changed node: {:?}", built.log);
    assert_eq!(about("pick_pack"), 1, "one log line for the old node: {:?}", built.log);
    assert!(built.log.iter().all(|l| l.starts_with("maeve-dialogue.toml:")), "{:?}", built.log);

    // A broken file keeps the last good words.
    let broken = spec::build(&default, &built.spec, Some("[general\ncancel = "), "maeve-dialogue.toml");
    assert_eq!(broken.spec, built.spec);
    assert_eq!(broken.log.len(), 1, "{:?}", broken.log);
    println!("an older live dialogue file keeps its edits and takes the new ladder questions: ok");
}
