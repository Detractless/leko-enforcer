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
    assert_eq!(last_user(&t), "Use 2 Apps");
    assert_eq!(t.ctx.dialog.history.turns().count(), turns + 1, "one turn");
    assert_eq!(t.ctx.dialog.frame.draft.as_ref().unwrap().apps.len(), 2);
    assert_eq!(t.node(), "ask_schedule", "the draft moved on");

    // Websites: a typed name is read like a typed site; an id that is no app is a typed name.
    let mut w = sites_question();
    w.pick(&targets("pick_site", &["youtube.com".into()])).expect("the line runs");
    assert_eq!(last_user(&w), "Use 1 Websites");
    assert_eq!(w.ctx.dialog.frame.draft.as_ref().unwrap().sites, ["youtube.com"]);

    let mut typed = apps_question(&[]);
    typed.pick(&targets("pick_app", &["slack".into()])).expect("the line runs");
    assert_eq!(typed.ctx.dialog.frame.draft.as_ref().unwrap().apps.len(), 1, "an unknown id reads as a typed name");

    // Fifty ids fill the draft in one turn.
    let mut many = sites_question();
    let ids: Vec<Value> = (0..50).map(|n| format!("site{n}.com").into()).collect();
    many.pick(&targets("pick_site", &ids)).expect("the line runs");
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
