//! flywheel-catalog-and-wording: turn ids go on after a restart, and each decision row keeps what
//! Maeve said and the question that was open.

use serde_json::Value;

use crate::book_setup::Setup;
use crate::scripted_thread::serial;

fn raw_rows(setup: &Setup) -> Vec<Value> {
    std::fs::read_to_string(&setup.log).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
}

fn first_turn_id(setup: &mut Setup) -> u64 {
    setup.say("hello");
    raw_rows(setup).last().unwrap()["turn_id"].as_u64().unwrap()
}

/// AC-009: "turn ids keep counting across a restart"
#[test]
fn turn_ids_keep_counting_across_a_restart() {
    let _lock = serial();

    // A log that ends at 25, with a half written line after it, makes the next turn 26.
    let mut setup = Setup::open();
    let rows = [3, 25].map(|id| format!(r#"{{"v":2,"ts_ms":5,"turn_id":{id},"playbook_id":"","outcome":"x"}}"#)).join("\n");
    std::fs::write(&setup.log, format!("{rows}\n{{\"v\":2,\"turn_id\":99,\"outc")).unwrap();
    assert_eq!(first_turn_id(&mut setup), 26);

    // The highest id counts, not the last row.
    let mut setup = Setup::open();
    let rows = [30, 12].map(|id| format!(r#"{{"v":2,"ts_ms":5,"turn_id":{id},"playbook_id":"","outcome":"x"}}"#)).join("\n");
    std::fs::write(&setup.log, format!("{rows}\n")).unwrap();
    assert_eq!(first_turn_id(&mut setup), 31);

    // The turns the ratings already took count too, when the log is behind them.
    let mut setup = Setup::open();
    std::fs::write(&setup.log, "{\"v\":2,\"turn_id\":4,\"outcome\":\"x\"}\n").unwrap();
    std::fs::write(setup.support.join("teacher_counter.json"), r#"{"rated_seen":[7,40,9]}"#).unwrap();
    assert_eq!(first_turn_id(&mut setup), 41);
    assert!(std::fs::read_to_string(setup.support.join("teacher_counter.json")).unwrap().contains("[7,40,9]"), "the counter file is only read");

    // With both files missing the count starts at 1.
    let mut setup = Setup::open();
    assert_eq!(first_turn_id(&mut setup), 1);
    println!("turn ids keep counting across a restart: ok");
}

/// AC-010: "each decision row holds the reply and the open question"
#[test]
fn each_decision_row_holds_the_reply_and_the_open_question() {
    let _lock = serial();
    let mut setup = Setup::open();
    let said = setup.say("Make a new rule");
    assert_eq!(setup.thread.ctx.dialog.frame.open.as_deref(), Some("ask_target_kind"));
    let next = setup.say("An app.");
    let rows = raw_rows(&setup);
    assert_eq!(rows.len(), 2);
    assert_eq!((rows[0]["reply"].as_str(), rows[0]["waiting_question"].clone()), (Some(said.as_str()), Value::Null));
    assert!(!said.is_empty());
    assert_eq!((rows[1]["reply"].as_str(), rows[1]["waiting_question"].as_str()), (Some(next.as_str()), Some("ask_target_kind")));
    assert!(rows.iter().all(|r| r.get("reply").is_some_and(Value::is_string) && r.get("waiting_question").is_some()), "{rows:?}");
    println!("each decision row holds the reply and the open question: ok");
}
