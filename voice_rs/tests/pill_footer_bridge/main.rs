//! The pill's footer answers reach voice as plain user turns, and every option has a spoken form.
//! Every test takes the serial lock first: the runtime folder and the words in use are shared.
#![allow(dead_code)]

#[path = "../site_candidates/test_rig.rs"]
mod test_rig;
mod stale_picks;

use std::path::Path;

use leko_voice::conversation::footer::line::{is_footer_line, parse, FooterLine};
use leko_voice::conversation::footer::pill_lines::action_of;
use leko_voice::conversation::footer::turn::run_line;
use leko_voice::conversation::footer_of;
use leko_voice::dialog::spec::{self, pick_option};
use test_rig::{at_site_question, in_front, list_in, serial, Recorder, Runtime, Thread, CHROME};

/// Runs one raw pill line the way the main loop does. None when the question is not open.
fn answer(thread: &mut Thread, raw: &str) -> Option<String> {
    let line = parse(raw).unwrap_or_else(|| panic!("not a footer line: {raw}"));
    let none = Path::new("");
    run_line(&thread.router, &Recorder::default(), &mut thread.ctx, &line, &thread.rules, none, none, None)
        .unwrap()
        .map(|result| result.speech.unwrap_or_default())
}

fn pick_line(node: &str, id: &str) -> String {
    format!("{{\"action\":\"footer_pick\",\"node\":\"{node}\",\"id\":\"{id}\"}}")
}

/// AC-006: "a footer pick becomes the same plain turn as speech"
#[test]
fn a_footer_pick_becomes_the_same_plain_turn_as_speech() {
    let _lock = serial();
    let runtime = Runtime::with_pages(&["reddit.com", "reddit.com", "youtube.com"]);
    let _front = in_front(Some(CHROME));

    // The option id (the domain) survives the line, and the reply is the one speech gets.
    let mut spoken = at_site_question();
    let said = spoken.say("the active tab");
    let mut clicked = at_site_question();
    assert_eq!(answer(&mut clicked, &pick_line("pick_site", "youtube.com")).as_deref(), Some(said.as_str()));
    assert_eq!(clicked.open_node(), spoken.open_node());
    assert_eq!(clicked.open_node().as_deref(), Some("ask_schedule"));

    // Typed text is the same turn as the same words said.
    let mut said_text = at_site_question();
    let by_speech = said_text.say("reddit.com");
    let mut typed = at_site_question();
    let text_line = r#"{"action":"footer_text","node":"pick_site","id":"type_sites","text":"reddit.com"}"#;
    assert_eq!(answer(&mut typed, text_line).as_deref(), Some(by_speech.as_str()));

    // A chosen file is the upload turn; the pill sends only its path.
    let file = list_in(runtime.path(), "sites.txt", b"reddit.com\nyoutube.com\n");
    let mut uploaded = at_site_question();
    let file_line = format!("{{\"action\":\"footer_file\",\"node\":\"pick_site\",\"id\":\"upload_sites\",\"path\":{:?}}}", file.display().to_string());
    let reply = answer(&mut uploaded, &file_line).expect("the question is open");
    assert!(reply.contains("reddit.com") || reply.to_lowercase().contains("schedule"), "{reply}");
    assert_eq!(uploaded.open_node().as_deref(), Some("ask_schedule"));

    // A click for a question that is no longer open changes nothing.
    assert_eq!(answer(&mut clicked, &pick_line("pick_site", "youtube.com")), None);
    assert_eq!(clicked.open_node().as_deref(), Some("ask_schedule"));
    // A type or upload option never arrives as a pick, and an unknown id is not an answer.
    assert_eq!(answer(&mut typed_fresh(), &pick_line("pick_site", "type_sites")), None);
    assert_eq!(answer(&mut typed_fresh(), &pick_line("pick_site", "no-such-option")), None);

    // The reader keeps the whole footer line and still turns plain actions into their word.
    assert_eq!(action_of(&pick_line("pick_site", "youtube.com")).as_deref(), Some(pick_line("pick_site", "youtube.com").as_str()));
    assert_eq!(action_of(r#"{"action":"ptt_start"}"#).as_deref(), Some("ptt_start"));
    assert_eq!(action_of("not json"), None);
    assert!(is_footer_line(&text_line) && !is_footer_line(r#"{"action":"stop"}"#));
    // Empty text and an empty path are not answers.
    assert_eq!(parse(r#"{"action":"footer_text","node":"n","id":"i","text":"  "}"#), None);
    assert_eq!(parse(r#"{"action":"footer_file","node":"n","id":"i","path":""}"#), None);
    assert!(matches!(parse(&pick_line("n", "i")), Some(FooterLine::Pick { .. })));
    println!("a footer pick becomes the same plain turn as speech: ok");
}

fn typed_fresh() -> Thread {
    at_site_question()
}

/// AC-016: "every footer option can also be answered by voice"
#[test]
fn every_footer_option_can_also_be_answered_by_voice() {
    let _lock = serial();
    let _runtime = Runtime::with_pages(&["news.example.com", "reddit.com", "reddit.com", "youtube.com"]);
    let _front = in_front(Some(CHROME));

    // Every selectable option of every question has words to say: its hears, a plain label, or
    // (for the generated app and pack lists) the name of the item itself.
    let mut checked = 0;
    for (id, node) in &spec::current().nodes {
        for option in &node.options {
            match option.mode.as_str() {
                "select" if option.source.is_none() => {
                    let form = option.hears.first().cloned().unwrap_or_else(|| option.label.clone());
                    assert!(!form.contains('{') && !form.ends_with('…'), "{id}.{} has no spoken form", option.id);
                    assert_eq!(pick_option(node, &form).map(|o| &o.id), Some(&option.id), "{id}: saying `{form}`");
                }
                "select" => assert!(!option.hears.is_empty() || matches!(option.source.as_deref(), Some("apps" | "packs" | "which_apps")), "{id}.{} has no spoken form", option.id),
                "type" | "upload" => assert!(option.label.ends_with('…'), "{id}.{} is typed or uploaded, said as the answer itself", option.id),
                other => panic!("{id}.{}: mode {other}", option.id),
            }
            checked += 1;
        }
    }
    assert!(checked >= 20, "only {checked} options were checked");

    // On the live question, clicking each tab option and saying it give the same reply.
    let footer = footer_of(&at_site_question().ctx);
    let shown = footer["options"].as_array().unwrap();
    let words = [("Active tab", "the active tab"), ("Most-used tab", "the most used tab")];
    for (label_start, said_words) in words {
        let option = shown.iter().find(|o| o["label"].as_str().unwrap().starts_with(label_start)).unwrap_or_else(|| panic!("{label_start} is offered: {shown:?}"));
        let mut spoken = at_site_question();
        let by_voice = spoken.say(said_words);
        let mut clicked = at_site_question();
        let by_click = answer(&mut clicked, &pick_line("pick_site", option["id"].as_str().unwrap()));
        assert_eq!(by_click.as_deref(), Some(by_voice.as_str()), "{label_start}");
    }
    println!("every footer option can also be answered by voice: ok");
}
