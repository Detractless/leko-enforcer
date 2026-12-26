//! AC-006 and AC-020 of `pill-thread-and-corner-menu`: a muted reply makes no sound and lets the
//! wake tone go, and a hush keeps the tone for the next press while a tap or a closed thread
//! leaves nothing running. The tone output is a stand-in; no sound stream is opened.

use crate::{headset, ms, wait_until, warmer, BOTH_ON};
use leko_voice::bluetooth_output::warm_window::Timing;
use leko_voice::conversation::pill_actions::{muted_reply_now, reading_ms, show_muted_reply, silence, Silence, THINK_MIN_MS};
use leko_voice::conversation::Conversation;
use leko_voice::ui_bridge::TurnRunner;
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

const TIMING: Timing = Timing { target: std::time::Duration::from_millis(40), after_reply: std::time::Duration::from_millis(150), cap: std::time::Duration::from_millis(5000) };

fn kinds(events: &[Value]) -> Vec<String> {
    events.iter().map(|e| e["type"].as_str().unwrap_or("").to_string() + ":" + e["state"].as_str().unwrap_or("")).collect()
}

/// "a muted reply shows its text, plays nothing and lets the wake tone go"
#[test]
fn a_muted_reply_shows_its_text_plays_nothing_and_lets_the_wake_tone_go() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("pill-config.json");
    std::fs::write(&config, r#"{"theme":"light"}"#).unwrap();
    let mut conv = Conversation::new(false);
    conv.set_muted(true, &config);
    assert!(conv.muted());

    let (w, _, tone) = warmer(headset(), BOTH_ON, TIMING);
    w.press();
    w.release();
    assert!(wait_until(ms(2000), || tone.alive() == 1), "the tone is on while she thinks");

    let mut events = Vec::new();
    let replied = Instant::now();
    muted_reply_now("It is ten past three.", &mut |e| events.push(e), &w);
    assert_eq!(kinds(&events), ["reply_card:", "state:idle"], "the text, then idle, and no speaking message");
    assert_eq!(events[0]["text"], "It is ten past three.");
    assert_eq!(events[0]["duration_ms"], 1250, "five words at four a second, so they come one at a time");
    assert!(replied.elapsed() < ms(500), "the card itself waits for nothing");

    assert!(wait_until(ms(3000), || tone.alive() == 0 && w.tone_threads() == 0), "the tone is let go after the short time");
    assert!(replied.elapsed() >= ms(130), "the tone went after {:?}, sooner than the usual window", replied.elapsed());
    assert_eq!((tone.opened(), w.tone_is_on()), (1, false), "one stream for the exchange, nothing pending");

    // An empty reply while muted still lets the tone go and shows no empty card.
    w.press();
    assert!(wait_until(ms(2000), || tone.alive() == 1));
    let mut empty = Vec::new();
    muted_reply_now("  ", &mut |e| empty.push(e), &w);
    assert_eq!(kinds(&empty), ["state:idle"]);
    assert!(wait_until(ms(3000), || tone.alive() == 0 && w.tone_threads() == 0));

    // The service takes the muted path before any speech starts, and never speaks on it.
    let main = include_str!("../../src/main.rs");
    let at = |needle: &str, from: usize| from + main[from..].find(needle).unwrap_or_else(|| panic!("{needle} is missing or out of order"));
    let muted = at("if conv.muted() {", 0);
    let shown = at("show_muted_reply(", muted);
    let other = at("} else {", shown);
    at("spawn_speech(&tts", other);
    assert!(!main[muted..other].contains("spawn_speech") && !main[muted..other].contains("event_speaking"), "the muted path makes no speech");
    // A mute click in the middle of a spoken reply cuts the voice and lets the tone go too. The
    // main loop hands the mute words to one call, and that call holds the step.
    at("leko_voice::model_choice::apply(word", at("leko_voice::model_choice::is_word(word) =>", 0));
    let words = include_str!("../../src/model_choice/mod.rs");
    let cut = words.find("conv.set_muted(").and_then(|p| words[p..].find("speech_cancel.store(true").map(|q| p + q)).expect("the mute step cuts the speech");
    assert!(words[cut..].find("live().settle()").is_some_and(|p| p < 120), "a mute click settles the tone");
    println!("a muted reply shows its text, plays nothing and lets the wake tone go: ok");
}

/// With the voice off "Thinking" stays up for its least time before the card, a stop in that
/// time drops the reply, and a long reply never takes more than six seconds to appear.
#[test]
fn a_voice_off_reply_keeps_thinking_up_first_and_a_stop_drops_it() {
    use std::sync::{Arc, Mutex};
    assert_eq!((reading_ms("One"), reading_ms("one two three four"), reading_ms(&"word ".repeat(80))), (250, 1000, 6000));
    let run = |turn_ms: u128| {
        let seen: Arc<Mutex<Vec<(Instant, Value)>>> = Arc::default();
        let mut cancel = Arc::new(AtomicBool::new(false));
        let into = Arc::clone(&seen);
        show_muted_reply(turn_ms, "It is ten past three.".to_string(), &mut cancel, move |e| into.lock().unwrap().push((Instant::now(), e)));
        (seen, cancel, Instant::now())
    };
    // A turn that answered at once: nothing for the least time, then the card and idle.
    let (seen, _cancel, began) = run(0);
    std::thread::sleep(ms(THINK_MIN_MS - 250));
    assert!(seen.lock().unwrap().is_empty(), "Thinking is still up");
    assert!(wait_until(ms(3000), || seen.lock().unwrap().len() == 2), "the card and idle come");
    let got = seen.lock().unwrap().clone();
    let waited = got[0].0.duration_since(began);
    println!("the card came {} ms after the reply was ready", waited.as_millis());
    assert!(waited >= ms(THINK_MIN_MS - 20), "{waited:?}");
    assert_eq!(kinds(&got.iter().map(|g| g.1.clone()).collect::<Vec<_>>()), ["reply_card:", "state:idle"]);
    // A turn that already took longer than the least time is not held back.
    let (seen, _cancel, began) = run(u128::from(THINK_MIN_MS) + 500);
    assert!(wait_until(ms(3000), || seen.lock().unwrap().len() == 2));
    assert!(seen.lock().unwrap()[0].0.duration_since(began) < ms(300), "a slow turn adds no wait");
    // A stop while Thinking is up: the reply never comes.
    let (seen, cancel, _) = run(0);
    cancel.store(true, Ordering::SeqCst);
    std::thread::sleep(ms(THINK_MIN_MS + 300));
    assert!(seen.lock().unwrap().is_empty(), "a stopped reply is dropped");
}

/// "a hush followed by a press keeps one wake tone and a tap leaves none"
#[test]
fn a_hush_followed_by_a_press_keeps_one_wake_tone_and_a_tap_leaves_none() {
    let (w, _, tone) = warmer(headset(), BOTH_ON, TIMING);
    let mut conv = Conversation::new(false);
    let mut runner = TurnRunner::new();
    let speech = AtomicBool::new(false);
    w.press();
    w.release();
    assert!(wait_until(ms(2000), || tone.alive() == 1));

    // A hush and the press right behind it: the same tone carries on, no second stream.
    silence(Silence::Hush, &mut conv, &mut runner, &speech, &w);
    assert!(speech.load(Ordering::SeqCst), "the speech is cut");
    w.press();
    std::thread::sleep(ms(400));
    assert_eq!((tone.opened(), tone.alive(), w.tone_threads()), (1, 1, 1), "400 ms later the one tone is still on");
    assert!(w.tone_is_on());

    // A quick tap (press, then the cancel) leaves nothing running.
    silence(Silence::Stop, &mut conv, &mut runner, &speech, &w);
    assert!(wait_until(ms(3000), || tone.alive() == 0 && w.tone_threads() == 0), "the tone goes after the tap");
    assert_eq!((tone.opened(), w.tone_is_on()), (1, false));

    // A closed thread: the tone goes too, with no new stream.
    w.press();
    assert!(wait_until(ms(2000), || tone.alive() == 1));
    silence(Silence::ThreadEnd, &mut conv, &mut runner, &speech, &w);
    assert!(wait_until(ms(3000), || tone.alive() == 0 && w.tone_threads() == 0), "the tone goes after thread_end");
    assert_eq!((tone.opened(), w.tone_is_on()), (2, false), "one new stream for the new press, none for the close");
    println!("a hush followed by a press keeps one wake tone and a tap leaves none: ok");
}
