//! What the playbook answers: the seed, a hit that skips the router, a waiting question that is
//! not hijacked, live values filled on the turn, and template lines checked one by one.

use std::collections::BTreeSet;

use leko_voice::playbook::teacher_check::closed_words::LIVE_VALUES;
use leko_voice::playbook::turn_hit::normalize;
use leko_voice::playbook::{self, Hit};

use crate::book_setup::Setup;
use crate::scripted_thread::serial;

const NOW: &str = "2026-12-10T15:42:00Z";

/// One learned entry in file form.
fn entry(id: &str, patterns: &[&str], templates: &[&str], prev_node: Option<&str>) -> String {
    let list = |items: &[&str]| items.iter().map(|item| format!("{item:?}")).collect::<Vec<_>>().join(", ");
    let node = prev_node.map(|node| format!("prev_node = {node:?}\n")).unwrap_or_default();
    format!("[[entry]]\nid = {id:?}\nstatus = \"live\"\npatterns = [{}]\ntemplates = [{}]\n{node}\n", list(patterns), list(templates))
}

/// "what time is it is answered from the seed and a near miss is not"
pub(crate) fn what_time_is_it_is_answered_from_the_seed_and_a_near_miss_is_not() {
    let _lock = serial();
    let mut setup = Setup::open();
    setup.at(NOW);
    assert_eq!(normalize("  What   TIME is it?! "), "what time is it");
    for said in ["what time is it", "What time is it?", "  what   time is it.  "] {
        assert_eq!(setup.say(said), "It's 3:42 PM.", "{said:?}");
    }
    assert_eq!(setup.calls(), 0, "the seed answers without the router");
    assert_eq!(setup.thread.said.lock().unwrap().last().map(String::as_str), Some("It's 3:42 PM."), "the reply is spoken too");

    // A near miss is not a hit: the router is asked and the live time is not said.
    for near in ["what time is it in Tokyo", "what time is it now"] {
        let before = setup.calls();
        let reply = setup.say(near);
        assert_ne!(reply, "It's 3:42 PM.", "{near:?}");
        assert!(setup.calls() > before, "{near:?} goes to the router");
    }

    // At most eight patterns count: the ninth is not read.
    let nine: Vec<String> = (1..=9).map(|n| format!("ask number {n} for the day")).collect();
    let refs: Vec<&str> = nine.iter().map(String::as_str).collect();
    setup.write_book(&entry("nine", &refs, &["It's {local_day}."], None));
    assert_eq!(setup.say("ask number 8 for the day"), "It's Thursday.");
    let before = setup.calls();
    assert_ne!(setup.say("ask number 9 for the day"), "It's Thursday.");
    assert!(setup.calls() > before, "the ninth pattern is not a hit");}

/// "a hit skips the router and a waiting question is not hijacked"
pub(crate) fn a_hit_skips_the_router_and_a_waiting_question_is_not_hijacked() {
    let _lock = serial();
    let mut setup = Setup::with(vec![crate::scripted_thread::site_rule("rd", "Block Reddit", &["reddit.com"], true)]);
    setup.at(NOW);
    setup.write_book(&entry("waiting.only", &["banana pudding"], &["It's {local_day}."], Some("pending_question")));
    assert_eq!(setup.say("what time is it"), "It's 3:42 PM.");
    assert_eq!(setup.calls(), 0, "a hit calls the router 0 times");

    // With no question waiting an entry that names a question cannot match.
    setup.say("banana pudding");
    assert!(setup.calls() > 0);

    // Turn off YouTube with no YouTube rule on: the offer waits for a yes.
    setup.say("Turn off YouTube.");
    let waiting = setup.thread.ctx.dialog.frame.open.clone().unwrap_or_else(|| "pending_question".to_string());
    assert!(setup.thread.ctx.dialog.frame.open.is_some() || setup.thread.ctx.dialog.frame.pending_question.is_some(), "a question is waiting");
    let rules = setup.thread.rules.clone();
    // The seed does not take over the waiting question.
    assert!(playbook::answer(&setup.thread.ctx, "what time is it", &rules, &setup.log).is_none(), "a waiting question is not hijacked");
    // An entry that names the waiting question does match while it waits.
    setup.write_book(&entry("waiting.only", &["banana pudding"], &["It's {local_day}."], Some(&waiting)));
    let hit = playbook::answer(&setup.thread.ctx, "banana pudding", &rules, &setup.log);
    assert_eq!(hit, Some(Hit::Reply { id: "waiting.only".to_string(), text: "It's Thursday.".to_string() }));
    let spoken = setup.say("what time is it");
    assert_ne!(spoken, "It's 3:42 PM.");}

/// "live values are filled on the turn and an unfillable entry is skipped"
pub(crate) fn live_values_are_filled_on_the_turn_and_an_unfillable_entry_is_skipped() {
    let _lock = serial();
    assert_eq!(LIVE_VALUES.len(), 5, "only five live values are allowed");
    let mut setup = Setup::with(vec![crate::scripted_thread::site_rule("rd", "Block Reddit", &["reddit.com"], true)]);
    setup.at(NOW);
    let book = [
        entry("live.rules", &["which rules are on"], &["{active_rules_summary}."], None),
        entry("live.left", &["how long is left"], &["It's {local_day}. {rule_time_left}."], None),
        entry("live.apps", &["which apps do you see"], &["{app_local_status}."], None),
        entry("live.unknown", &["say the secret"], &["It's {secret}."], None),
    ]
    .concat();
    setup.write_book(&book);

    // Filled on the turn: the rules are read at this moment, not stored with the entry.
    let first = setup.say("which rules are on");
    assert_eq!(first, "1 rule set up, on right now: Block Reddit.");
    // A rule that is saved but off is still counted, so "none on" is never read as "none set up".
    setup.save_rules(vec![crate::scripted_thread::site_rule("rd", "Block Reddit", &["reddit.com"], false)]);
    assert_eq!(setup.say("which rules are on"), "1 rule set up, none on right now.");
    setup.save_rules(Vec::new());
    let second = setup.say("which rules are on");
    assert_eq!(second, "no rules set up.");
    assert_eq!(setup.calls(), 0, "both turns were hits");

    // A value that cannot be filled skips the entry, and the turn goes on to the router.
    for said in ["how long is left", "which apps do you see", "say the secret"] {
        let before = setup.calls();
        let reply = setup.say(said);
        assert!(setup.calls() > before, "{said:?} goes on to the router");
        assert!(!reply.contains("Thursday"), "{reply}");
        if said == "which apps do you see" {
            setup.thread.install(&[("Notion", "com.notion.id")], &[]);
        }
    }
    let before = setup.calls();
    assert!(setup.say("which apps do you see").contains("on this Mac"), "the apps are counted when there are some");
    assert_eq!(setup.calls(), before, "now it is a hit");}

/// "a reworded sentence meets the front readers again"
pub(crate) fn a_reworded_sentence_meets_the_front_readers_again() {
    let _lock = serial();
    let mut setup = Setup::open();
    // The words of the pattern say nothing of usage; only the learned rewording does.
    setup.write_book("[[entry]]\nid = \"teacher.days\"\nstatus = \"live\"\npatterns = [\"how did the last 5 days go for me\"]\n[entry.route]\nlabel = \"inspect_state\"\nsub_label = \"\"\nsentence = \"Show my usage over the last 5 days.\"\n");
    let said = setup.say("How did the last 5 days go for me?");
    assert!(said.contains("last 5 days"), "{said}");
    assert_eq!(setup.calls(), 0, "the router was not asked");
    let frame = &setup.thread.ctx.dialog.frame;
    assert_eq!(frame.open.as_deref(), Some("usage_card"), "the usage card is shown");
    assert_eq!(frame.payload.as_ref().and_then(|card| card["usage_card"]["days"].as_array().map(Vec::len)), Some(5));
    assert_eq!(setup.rows().last().unwrap().playbook_id, "teacher.days");
}

/// "a bad template line is dropped and the others still rotate"
pub(crate) fn a_bad_template_line_is_dropped_and_the_others_still_rotate() {
    let _lock = serial();
    let mut setup = Setup::open();
    setup.at(NOW);
    let lines = ["It's {local_day}.", "Notion is a note-taking app.", "It's {local_time}.", "Hello. Hi. Sure."];
    let book = [entry("rotate", &["say something nice"], &lines, None), entry("none.pass", &["tell me a story"], &["Notion is a note-taking app."], None)].concat();
    setup.write_book(&book);

    let mut heard = BTreeSet::new();
    for _ in 0..8 {
        heard.insert(setup.say("say something nice"));
    }
    let want: BTreeSet<String> = ["It's Thursday.", "It's 3:42 PM."].iter().map(|s| s.to_string()).collect();
    assert_eq!(heard, want, "the two good lines rotate and the bad ones are never said");
    assert_eq!(setup.calls(), 0);

    // An entry with no passing line is never served.
    let reply = setup.say("tell me a story");
    assert!(setup.calls() > 0, "an entry with no passing line goes on to the router");
    assert!(!reply.contains("Notion"), "{reply}");
    // The dropped lines stay in the file.
    assert!(setup.book_text().contains("Notion is a note-taking app.") || setup.book_text() == book);}
