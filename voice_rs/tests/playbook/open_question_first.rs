//! An open question is answered before the learned playbook, so a learned entry can never hijack
//! the answer to a question with buttons.

use leko_voice::dialog::spec;

use crate::book_setup::Setup;
use crate::scripted_thread::serial;

/// Two live, priority entries that both name the open target question.
const BOOK: &str = r#"
v = 2

[[entry]]
id = "learned.an_app"
status = "live"
priority = true
patterns = ["an app"]
templates = ["Which day is it today?"]
prev_node = "ask_target_kind"

[[entry]]
id = "learned.list_targets"
status = "live"
priority = true
patterns = ["list the targets of my current rules"]
prev_node = "ask_target_kind"

[entry.route]
label = "list_rules"
sub_label = ""
sentence = "list the targets of my current rules"
"#;

/// AC-006: "an open question beats every learned entry"
#[test]
fn an_open_question_beats_every_learned_entry() {
    let _lock = serial();
    let mut setup = Setup::open();
    setup.write_book(BOOK);
    assert_eq!(setup.say("Make a new rule"), spec::node_say("ask_target_kind", &[]));
    assert_eq!(setup.thread.ctx.dialog.frame.open.as_deref(), Some("ask_target_kind"));

    let before = setup.rows().len();
    assert_eq!(setup.say("An app."), spec::node_say("ask_app_kind", &[]), "the answer picks Apps");
    assert_eq!(setup.thread.ctx.dialog.frame.open.as_deref(), Some("ask_app_kind"));
    let rows = setup.rows();
    assert!(rows.len() > before, "the turn wrote its row");
    assert!(rows[before..].iter().all(|row| row.playbook_id.is_empty()), "no playbook id is logged: {:?}", &rows[before..]);
    println!("an open question beats every learned entry: ok");
}
