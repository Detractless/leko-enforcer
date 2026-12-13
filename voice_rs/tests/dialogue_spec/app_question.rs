//! full-app-discovery: the app question offers every app, asks which one when two match about
//! equally, and never guesses a name that matches nothing.

use leko_voice::conversation::footer_of;
use leko_voice::dialog::spec;

use crate::scripted_thread::{serial, Thread};

const TYPE_APP: &str = "Type app name…";

fn labels(thread: &Thread) -> Vec<String> {
    let footer = footer_of(&thread.ctx);
    footer["options"].as_array().unwrap().iter().map(|o| o["label"].as_str().unwrap().to_string()).collect()
}

/// A thread with `apps` installed (`running` ones running), asked "Which apps should I use?".
fn at_app_question(apps: &[&str], running: &[&str]) -> Thread {
    let mut thread = Thread::open();
    let installed: Vec<(&str, String)> = apps.iter().map(|n| (*n, format!("com.test.{}", n.replace(' ', "-")))).collect();
    let refs: Vec<(&str, &str)> = installed.iter().map(|(n, id)| (*n, id.as_str())).collect();
    thread.install(&refs, running);
    thread.say("Do I have any rules?");
    thread.say("Yes");
    thread.say("apps");
    assert_eq!(thread.say("specific apps"), "Which apps should I use?");
    assert_eq!(thread.open_node().as_deref(), Some("pick_app"));
    thread
}

/// AC-009: "two close app matches ask which one"
#[test]
fn two_close_app_matches_ask_which_one() {
    let _lock = serial();
    let mut thread = at_app_question(&["Adobe Acrobat", "Adobe Photoshop", "Slack"], &[]);
    assert_eq!(thread.say("Adobe"), "Which one?", "two Adobe apps are not guessed");
    assert_eq!(thread.open_node().as_deref(), Some("ask_which_app"));
    assert_eq!(labels(&thread), ["Adobe Acrobat", "Adobe Photoshop"], "the options are those apps");
    let next = thread.say("Adobe Photoshop");
    assert!(next.starts_with("What schedule"), "a pick carries on like a normal app answer: {next}");
    assert_eq!(thread.open_node().as_deref(), Some("ask_schedule"));

    // A tap on one of the offered apps goes the same way.
    let mut tapped = at_app_question(&["Adobe Acrobat", "Adobe Photoshop"], &[]);
    tapped.say("adobe");
    let reply = tapped.pick(Some("ask_which_app"), "Adobe Acrobat").unwrap();
    assert!(reply.starts_with("What schedule"), "{reply}");

    // One running app of the two wins the tie, so nothing is asked.
    let mut running = at_app_question(&["Adobe Acrobat", "Adobe Photoshop"], &["Adobe Photoshop"]);
    assert!(running.say("Adobe").starts_with("What schedule"));
    println!("two close app matches ask which one: ok");
}

/// AC-011: "an unknown app name is not guessed and the list is offered again"
#[test]
fn an_unknown_app_name_is_not_guessed_and_the_list_is_offered_again() {
    let _lock = serial();
    let mut thread = at_app_question(&["Stocks", "Slick Notes", "Spotify"], &[]);
    let before = labels(&thread);
    for made_up in ["Flibbertigibbet", "Slack"] {
        let reply = thread.say(made_up);
        assert_eq!(reply, spec::say("errors.app_not_found", &[("name", made_up)]));
        assert!(reply.contains(&format!("can't find an app called {made_up} on this Mac")), "{reply}");
        assert_eq!(thread.open_node().as_deref(), Some("pick_app"), "the question stays open");
        assert_eq!(labels(&thread), before, "the list is shown again");
        assert!(thread.saved().is_empty(), "nothing was blocked");
    }
    println!("an unknown app name is not guessed and the list is offered again: ok");
}

/// AC-012: "the app question lists every app with running apps first"
#[test]
fn the_app_question_lists_every_app_with_running_apps_first() {
    let _lock = serial();
    let mut names: Vec<String> = (0..80).map(|n| format!("Tool {n:02}")).collect();
    names.extend(["apple", "Banana", "cherry"].map(String::from));
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let thread = at_app_question(&refs, &["Tool 50", "cherry", "Tool 07"]);
    let shown = labels(&thread);
    assert_eq!(shown.len(), 84, "83 apps and the type option");
    assert_eq!(shown[..3], ["cherry", "Tool 07", "Tool 50"], "running apps first, A to Z among themselves");
    assert_eq!(shown[3..6], ["apple", "Banana", "Tool 00"], "then the rest A to Z ignoring case");
    assert_eq!(shown[83], TYPE_APP);
    assert!(!shown[3..83].contains(&"Tool 50".to_string()), "a running app is listed once");
    println!("the app question lists every app with running apps first: ok");
}
