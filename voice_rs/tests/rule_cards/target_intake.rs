use std::sync::Mutex;

use leko_voice::dialog::candidates::front_app;
use serde_json::{json, Value};

use crate::{make_app, Thread};

/// Tests that point `WAE_RUNTIME_DIR` at a fixture log take this lock.
static RUNTIME: Mutex<()> = Mutex::new(());

fn apps_question(extra: &[(&str, &str)]) -> Thread {
    let mut t = Thread::open();
    t.install(&[("Xcode", "com.apple.dt.Xcode"), ("Slack", "com.tinyspeck.slackmacgap")]);
    if !extra.is_empty() {
        t.install(extra);
    }
    t.walk(&["make a rule", "apps", "specific apps"]);
    assert_eq!(t.node(), "pick_app");
    t
}

fn sites_question() -> Thread {
    let mut t = Thread::open();
    t.walk(&["make a rule", "websites", "specific websites"]);
    assert_eq!(t.node(), "pick_site");
    t
}

fn targets(node: &str, ids: &[Value]) -> String {
    json!({ "action": "footer_targets", "node": node, "ids": ids }).to_string()
}

fn last_user(t: &Thread) -> String {
    t.ctx.dialog.history.turns().last().expect("a turn").user.clone()
}

/// AC-003: "footer_targets fills one to fifty targets in one turn."
#[test]
fn footer_targets_fills_one_to_fifty_targets_in_one_turn() {
    let mut t = apps_question(&[]);
    let (xcode, slack) = {
        let catalog = t.ctx.apps.apps();
        let id = |name: &str| format!("app:{}", catalog.iter().find(|a| a.name == name).unwrap().path.display());
        (id("Xcode"), id("Slack"))
    };
    let turns = t.ctx.dialog.history.turns().count();
    t.pick(&targets("pick_app", &[xcode.clone().into(), slack.into()])).expect("the line runs");
    assert_eq!(last_user(&t), "Xcode, Slack", "the message names every picked app, in the order picked");
    assert_eq!(t.ctx.dialog.history.turns().count(), turns + 1, "one turn");
    assert_eq!(t.ctx.dialog.frame.draft.as_ref().unwrap().apps.len(), 2);
    assert_eq!(t.node(), "ask_schedule", "the draft moved on");

    // Websites: a typed name is read like a typed site; an id that is no app is a typed name.
    let mut w = sites_question();
    w.pick(&targets("pick_site", &["youtube.com".into()])).expect("the line runs");
    assert_eq!(last_user(&w), "youtube.com");
    assert_eq!(w.ctx.dialog.frame.draft.as_ref().unwrap().sites, ["youtube.com"]);
    let mut two = sites_question();
    let line = targets("pick_site", &["youtube.com".into(), "example.com".into()]);
    let bubble = leko_voice::conversation::footer::line::parse(&line).and_then(|line| leko_voice::conversation::footer::turn::bubble_words(&two.ctx, &line));
    assert_eq!(bubble.as_deref(), Some("youtube.com, example.com"), "the bubble the pill shows");
    two.pick(&line).expect("the line runs");
    assert_eq!(last_user(&two), "youtube.com, example.com");

    let mut typed = apps_question(&[]);
    typed.pick(&targets("pick_app", &["slack".into()])).expect("the line runs");
    assert_eq!(typed.ctx.dialog.frame.draft.as_ref().unwrap().apps.len(), 1, "an unknown id reads as a typed name");
    assert_eq!(last_user(&typed), "slack", "a typed name shows as it was typed");

    // A name that reads like a command is only shown: the turn still fills the draft.
    let mut odd = apps_question(&[("Dark Mode", "com.example.darkmode"), ("Thanks", "com.example.thanks")]);
    let ids: Vec<Value> = odd.ctx.apps.apps().iter().filter(|a| a.name != "Xcode" && a.name != "Slack").map(|a| format!("app:{}", a.path.display()).into()).collect();
    odd.pick(&targets("pick_app", &ids)).expect("the line runs");
    assert_eq!(odd.ctx.dialog.frame.draft.as_ref().unwrap().apps.len(), 2, "both apps are in the draft");
    assert_eq!(odd.node(), "ask_schedule", "no name was read as a command");
    assert!(last_user(&odd).contains("Dark Mode") && last_user(&odd).contains("Thanks") && last_user(&odd).contains(", "), "{}", last_user(&odd));

    // Fifty ids fill the draft in one turn, and the bubble names all fifty.
    let mut many = sites_question();
    let ids: Vec<Value> = (0..50).map(|n| format!("site{n}.com").into()).collect();
    let line = targets("pick_site", &ids);
    let bubble = leko_voice::conversation::footer::line::parse(&line).and_then(|line| leko_voice::conversation::footer::turn::bubble_words(&many.ctx, &line)).unwrap_or_default();
    assert_eq!(bubble.split(", ").count(), 50, "{bubble}");
    many.pick(&line).expect("the line runs");
    assert_eq!(many.ctx.dialog.frame.draft.as_ref().unwrap().sites.len(), 50);

    // Bad lines change nothing: empty, 51 ids, a non-string id, a node that is not open.
    let too_many: Vec<Value> = (0..51).map(|n| format!("site{n}.com").into()).collect();
    for line in [
        targets("pick_site", &[]),
        targets("pick_site", &too_many),
        targets("pick_site", &[json!(7)]),
        targets("pick_app", &["xcode".into()]),
    ] {
        let mut t = sites_question();
        let before = (t.node(), t.ctx.dialog.history.turns().count());
        let sites_before = t.ctx.dialog.frame.draft.as_ref().map(|d| d.sites.clone());
        let _ = t.pick(&line);
        assert_eq!((t.node(), t.ctx.dialog.history.turns().count()), before, "{line}");
        assert_eq!(t.ctx.dialog.frame.draft.as_ref().map(|d| d.sites.clone()), sites_before, "{line}");
        assert!(t.saved().is_empty());
    }
}

/// Two or more picked apps are said as a count in every later line. One app keeps its name, and
/// websites keep their names while those are the shorter way to say them.
#[test]
fn a_picked_list_is_said_as_a_count_when_that_is_shorter() {
    let app_ids = |t: &Thread, names: &[&str]| -> Vec<Value> {
        let catalog = t.ctx.apps.apps();
        names.iter().map(|name| format!("app:{}", catalog.iter().find(|a| &a.name == name).unwrap().path.display()).into()).collect()
    };
    let asked = |t: &mut Thread, line: &str| t.pick(line).expect("the line runs").speech.unwrap_or_default();

    let mut t = apps_question(&[]);
    let ids = app_ids(&t, &["Xcode", "Slack"]);
    assert_eq!(asked(&mut t, &targets("pick_app", &ids)), "What schedule should I use for the 2 apps you chose?");
    let heard: Vec<String> = ["usage limit", "daily", "30 minutes", "force close", "Focus", "save"].iter().map(|said| t.say(said)).collect();
    let all = heard.join(" | ");
    for line in ["What should happen when one of the 2 apps is opened?", "Here is the rule for the 2 apps you chose.", "Limited 2 apps to 30 minutes a day."] {
        assert!(all.contains(line), "{line}: {all}");
    }
    assert!(!all.contains("the application"), "no app is named one by one: {all}");
    assert_eq!(t.saved().len(), 1, "the rule is saved");

    let mut one = apps_question(&[]);
    let id = app_ids(&one, &["Xcode"]);
    assert_eq!(asked(&mut one, &targets("pick_app", &id)), "What schedule should I use for the application Xcode?");

    let mut pair = sites_question();
    assert_eq!(asked(&mut pair, &targets("pick_site", &["youtube.com".into(), "example.com".into()])), "What schedule should I use for YouTube and example.com?");
    let mut many = sites_question();
    let sites: Vec<Value> = (0..5).map(|n| format!("site{n}.com").into()).collect();
    assert_eq!(asked(&mut many, &targets("pick_site", &sites)), "What schedule should I use for the 5 websites you chose?");
}

/// AC-004: "The target picker lists running apps first and tags the active tab."
#[test]
fn target_picker_lists_running_apps_first_and_tags_the_active_tab() {
    let mut t = Thread::open();
    t.install(&[("Alpha", "com.example.alpha"), ("Zeta", "com.example.zeta")]);
    // A second Zeta in another folder: same name, different id.
    let other = t.apps_dir.join("More");
    std::fs::create_dir_all(&other).unwrap();
    make_app(&other, "Zeta", "com.example.zeta2");
    t.ctx.apps = leko_voice::dialog::setup::AppCatalog::new(
        vec![t.apps_dir.clone(), other.clone()],
        std::sync::Arc::new(leko_voice::dialog::setup::running_apps::FixedRunning(vec![t.apps_dir.join("Zeta.app")])),
    );
    t.ctx.apps.refresh();
    t.walk(&["make a rule", "apps", "specific apps"]);
    let picker = t.payload().expect("a payload")["target_picker"].clone();
    assert_eq!(picker["kind"], "apps");
    let items = picker["items"].as_array().unwrap();
    assert!(items[0]["name"].as_str().unwrap().starts_with("Zeta"), "{picker}");
    assert_eq!(items[0]["tag"], "Running", "{picker}");
    let zetas: Vec<&Value> = items.iter().filter(|i| i["name"].as_str().unwrap().starts_with("Zeta")).collect();
    assert_eq!(zetas.len(), 2);
    assert_ne!(zetas[0]["id"], zetas[1]["id"], "stable distinct ids");
    assert!(picker["chosen"].as_array().unwrap().is_empty());

    // Websites: the active tab of a browser in front, then recent pages, then the common sites.
    let _guard = RUNTIME.lock().unwrap_or_else(|e| e.into_inner());
    let dir = tempfile::tempdir().unwrap();
    let rows = ["recent-one.com", "recent-two.com", "tab-now.com"];
    let text: String = rows
        .iter()
        .map(|d| format!("{{\"url\":\"https://{d}/x\",\"domain\":\"{d}\",\"verdict\":\"allow\",\"blocked\":false}}\n"))
        .collect();
    std::fs::write(dir.path().join("evaluations.jsonl"), text).unwrap();
    std::env::set_var("WAE_RUNTIME_DIR", dir.path());
    let _front = front_app::force(Some("com.google.Chrome"));
    let mut s = Thread::open();
    s.walk(&["make a rule", "websites", "specific websites"]);
    std::env::remove_var("WAE_RUNTIME_DIR");
    let picker = s.payload().expect("a payload")["target_picker"].clone();
    assert_eq!(picker["kind"], "sites");
    let items = picker["items"].as_array().unwrap();
    assert_eq!((items[0]["name"].as_str(), items[0]["tag"].as_str()), (Some("tab-now.com"), Some("Active tab")), "{picker}");
    let names: Vec<&str> = items.iter().filter_map(|i| i["name"].as_str()).collect();
    let at = |name: &str| names.iter().position(|n| *n == name).unwrap_or_else(|| panic!("{name} in {names:?}"));
    assert!(at("recent-two.com") < at("youtube.com") && at("recent-one.com") < at("youtube.com"), "{names:?}");
}
