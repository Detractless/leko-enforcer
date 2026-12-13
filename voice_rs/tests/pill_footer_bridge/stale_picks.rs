//! A footer pick for a question that is not open is replayed or answered, never dropped, and
//! writes one decision row either way.

use std::path::Path;

use leko_voice::conversation::footer::line::parse;
use leko_voice::conversation::footer::stale_pick::{is_stale, run};
use leko_voice::conversation::footer_of;
use leko_voice::dialog::spec;

use crate::test_rig::{serial, Recorder, Thread};
use crate::{answer, pick_line};

/// Runs one late pick the way the main loop does, with the decision log at `log`.
fn late(thread: &mut Thread, node: &str, id: &str, log: &Path) -> String {
    let line = parse(&pick_line(node, id)).unwrap();
    assert!(is_stale(&thread.ctx, &line), "{node}/{id} is a late pick");
    let none = Path::new("");
    let result = run(&thread.router, &Recorder::default(), &mut thread.ctx, &line, &thread.rules, none, log, None).unwrap();
    result.speech.expect("a late pick always gets a reply")
}

fn rows(log: &Path) -> usize {
    std::fs::read_to_string(log).unwrap_or_default().lines().count()
}

/// AC-009: "a late pick is replayed or answered and never ignored"
#[test]
fn a_late_pick_is_replayed_or_answered_and_never_ignored() {
    let _lock = serial();
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("decision_log.jsonl");

    // A replay node is reopened: the late pick gets the reply an in-time pick gets.
    let mut in_time = Thread::open();
    in_time.say("Make a new rule");
    let expected = answer(&mut in_time, &pick_line("ask_target_kind", "apps")).expect("open in time");
    let mut replayed = Thread::open();
    assert_eq!(replayed.open_node(), None);
    assert_eq!(late(&mut replayed, "ask_target_kind", "apps", &log), expected);
    assert_eq!(replayed.open_node(), in_time.open_node());
    assert_eq!(replayed.open_node().as_deref(), Some("ask_app_kind"));
    assert_eq!(rows(&log), 1, "one decision row for the replayed pick");

    // A replayed ask_app_kind pick after its draft was dropped starts a fresh draft.
    let mut app_in_time = Thread::open();
    app_in_time.say("create an app rule");
    let expected = answer(&mut app_in_time, &pick_line("ask_app_kind", "specific_apps")).expect("open in time");
    let mut app_late = Thread::open();
    assert_eq!(late(&mut app_late, "ask_app_kind", "specific_apps", &log), expected);
    assert_eq!(app_late.open_node(), app_in_time.open_node());
    assert_eq!(rows(&log), 2);

    // Any other node gets the timed out reply and the empty footer.
    let mut other = Thread::open();
    assert_eq!(late(&mut other, "pick_site", "youtube.com", &log), spec::say("general.timed_out", &[]));
    assert_eq!(other.open_node(), None);
    assert_eq!(footer_of(&other.ctx)["node"], serde_json::Value::Null, "the empty footer goes out");
    assert!(other.saved().is_empty(), "nothing was changed");
    assert_eq!(rows(&log), 3, "one decision row for the timed out pick");

    // An option the replay node does not offer is answered, not dropped.
    let mut unknown = Thread::open();
    assert_eq!(late(&mut unknown, "ask_target_kind", "no-such-option", &log), spec::say("general.timed_out", &[]));
    assert_eq!(rows(&log), 4);

    // A pick for the open question is not late.
    let mut open = Thread::open();
    open.say("Make a new rule");
    assert!(!is_stale(&open.ctx, &parse(&pick_line("ask_target_kind", "apps")).unwrap()));
    println!("a late pick is replayed or answered and never ignored: ok");
}
