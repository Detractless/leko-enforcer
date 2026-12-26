//! AC-007 to AC-009: how long a reply waits for the earbuds, and what a stop does to it.

use crate::{headset, laptop, ms, reply, wait_until, warmer, BOTH_ON};
use leko_voice::bluetooth_output::warm_window::{Timing, WarmWindow};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

fn secs(n: f64) -> Duration {
    Duration::from_millis((n * 1000.0).round() as u64)
}

/// "a cold reply waits only the missing warm up and a warm reply waits nothing"
#[test]
fn a_cold_reply_waits_only_the_missing_warm_up_and_a_warm_reply_waits_nothing() {
    // The live times on a made-up clock.
    let live = Timing::LIVE;
    assert_eq!(live.target, ms(650));
    let t0 = Instant::now();
    let at = |s: f64| t0 + secs(s);
    let mut window = WarmWindow::new();
    assert_eq!(window.missing_wait(at(0.0), live.target), Duration::ZERO, "no tone, so nothing to wait for");
    window.request(at(0.0), live.cap);
    assert_eq!(window.missing_wait(at(0.0), live.target), ms(650), "still opening: the full warm-up, never more");
    window.opened(at(0.1));
    assert_eq!(window.missing_wait(at(0.1), live.target), ms(650));
    assert_eq!(window.missing_wait(at(0.3), live.target), ms(450), "200 ms played, 450 ms missing");
    assert_eq!(window.missing_wait(at(0.75), live.target), Duration::ZERO);
    assert_eq!(window.missing_wait(at(3.0), live.target), Duration::ZERO, "a normal press: the reply waits 0 ms");
    window.failed();
    assert_eq!(window.missing_wait(at(3.0), live.target), Duration::ZERO, "a tone that failed is not waited for");

    // A 40 s hold: the tone lapsed at 30 s. The release starts it again, so by the time the
    // reply is ready (1.5 s of thinking) the earbuds are awake and the reply waits 0 ms.
    let mut window = WarmWindow::new();
    window.request(at(0.0), live.cap);
    window.opened(at(0.05));
    assert_eq!(window.due(at(30.0)), Some(Duration::ZERO));
    window.close();
    assert!(window.request(at(40.0), live.cap), "the release starts the tone again");
    window.opened(at(40.05));
    assert_eq!(window.missing_wait(at(41.5), live.target), Duration::ZERO, "after a 40 s hold the reply waits 0 ms");
    assert_eq!(window.missing_wait(at(40.25), live.target), ms(450), "a reply 0.25 s after the release waits only the rest");

    // Real threads and the live 0.65 s target. An unprompted reply on cold earbuds waits the
    // warm-up, and not more.
    let (w, _, tone) = warmer(headset(), BOTH_ON, live);
    let cold = reply(&w, None, ms(20));
    assert!(cold.finished && tone.opened() == 1);
    assert!(cold.waited >= ms(600) && cold.waited <= ms(900), "a cold reply waited {:?}, want about 650 ms", cold.waited);

    // A reply right after it finds the earbuds awake.
    let warm = reply(&w, None, ms(20));
    assert!(warm.waited < ms(50), "a warm reply waited {:?}", warm.waited);
    w.settle();

    // 300 ms after a press only the missing 350 ms are waited.
    let (w, _, tone) = warmer(headset(), BOTH_ON, live);
    w.press();
    assert!(wait_until(ms(2000), || tone.alive() == 1));
    std::thread::sleep(ms(300));
    w.release();
    let partly = reply(&w, None, ms(20));
    assert!(partly.waited >= ms(250) && partly.waited <= ms(450), "a half warm reply waited {:?}, want about 350 ms", partly.waited);
    w.settle();

    // A normal press: speaking and thinking take longer than the warm-up, so the reply waits 0 ms.
    let (w, _, _) = warmer(headset(), BOTH_ON, live);
    w.press();
    std::thread::sleep(ms(750));
    w.release();
    let normal = reply(&w, None, ms(20));
    assert!(normal.waited < ms(50), "a reply after a normal press waited {:?}", normal.waited);
    w.settle();

    // On the laptop speakers nothing is ever waited.
    let (w, _, _) = warmer(laptop(), BOTH_ON, live);
    assert!(reply(&w, None, ms(20)).waited < ms(50));

    // The long hold on real threads, scaled down: cap 300 ms, target 100 ms.
    let timing = Timing { target: ms(100), after_reply: ms(100), cap: ms(300) };
    let (w, _, tone) = warmer(headset(), BOTH_ON, timing);
    w.press();
    assert!(wait_until(ms(2000), || tone.alive() == 1));
    assert!(wait_until(ms(3000), || tone.alive() == 0 && w.tone_threads() == 0), "the tone lapses during a hold longer than the cap");
    w.release();
    assert!(wait_until(ms(2000), || tone.alive() == 1 && tone.opened() == 2), "the release starts the tone again");
    std::thread::sleep(ms(150));
    let after_long_hold = reply(&w, None, ms(20));
    assert!(after_long_hold.waited < ms(50), "the reply after a long hold waited {:?}", after_long_hold.waited);
    w.settle();

    // And if no reply ever comes after such a release, the fresh cap still ends the tone.
    w.press();
    assert!(wait_until(ms(3000), || tone.alive() == 0 && w.tone_threads() == 0));
    w.release();
    let released = Instant::now();
    assert!(wait_until(ms(2000), || tone.alive() == 1));
    assert!(wait_until(ms(3000), || tone.alive() == 0 && w.tone_threads() == 0), "the fresh cap must end the tone");
    assert!(released.elapsed() >= ms(280), "the tone ended {:?} after the release, before the fresh cap", released.elapsed());
    println!("a cold reply waits only the missing warm up and a warm reply waits nothing: ok");
}

/// "the reply card and the sound start together after the wait"
#[test]
fn the_reply_card_and_the_sound_start_together_after_the_wait() {
    // Cold earbuds: the audio is made first, then the wait, then the card, then the sound.
    let (w, audio, _) = warmer(headset(), BOTH_ON, Timing::LIVE);
    let cold = reply(&w, None, ms(20));
    assert_eq!(cold.steps, ["made", "card", "sound"]);
    assert_eq!(audio.checks(), 1);
    assert!(cold.waited >= ms(600), "the card came {:?} after the audio was ready: it did not wait for the earbuds", cold.waited);
    assert!(cold.card_to_sound < ms(30), "the sound started {:?} after the card", cold.card_to_sound);

    // Warm earbuds: same order, no gap anywhere.
    let warm = reply(&w, None, ms(20));
    assert_eq!(warm.steps, ["made", "card", "sound"]);
    assert!(warm.waited < ms(50) && warm.card_to_sound < ms(30));
    w.settle();

    // The card gets the length of the audio, as before.
    let mut card_ms = 0;
    w.speak(None, || Some(((), 1234)), |length| card_ms = length, |()| ());
    assert_eq!(card_ms, 1234);
    w.settle();

    // The voice service sends the card and the speaking state from that same step, and the
    // player hands its `on_ready` to the wait, so no card can be sent before it.
    let root = env!("CARGO_MANIFEST_DIR");
    let player = std::fs::read_to_string(format!("{root}/src/audio.rs")).unwrap();
    let speak = &player[player.find("pub fn speak_macos_with_levels").unwrap()..];
    assert_eq!(speak.matches("on_ready(").count(), 1, "on_ready is called in one place only");
    assert!(speak.contains("live().speak(cancel, make, |ms| { duration_ms = ms; on_ready(ms) }, play)"));
    assert!(speak.find("afplay").unwrap() > speak.find("let play =").unwrap(), "the sound starts inside the play step");
    let service = std::fs::read_to_string(format!("{root}/src/main.rs")).unwrap();
    let ready = &service[service.find("|duration_ms| {").unwrap()..];
    let (card, speaking) = (ready.find("event_reply_card").unwrap(), ready.find("event_speaking").unwrap());
    assert!(card < speaking && speaking < 400, "the card and the speaking state are sent together when the reply is ready");
    println!("the reply card and the sound start together after the wait: ok");
}

/// "a stop during the wait sends no card and plays no sound"
#[test]
fn a_stop_during_the_wait_sends_no_card_and_plays_no_sound() {
    let (w, _, tone) = warmer(headset(), BOTH_ON, Timing::LIVE);
    let cancel = AtomicBool::new(false);
    let began = Instant::now();
    let stopped = std::thread::scope(|scope| {
        let waiting = scope.spawn(|| reply(&w, Some(&cancel), ms(20)));
        std::thread::sleep(ms(150));
        // The voice service sets the reply's stop flag first, then lets the tone go.
        cancel.store(true, Ordering::SeqCst);
        w.settle();
        waiting.join().unwrap()
    });
    let took = began.elapsed();
    assert_eq!(stopped.steps, ["made"], "no card and no sound after a stop");
    assert!(!stopped.finished);
    assert!(took < ms(400), "the stop ended the wait after {took:?}, it must not run the full 650 ms");
    assert_eq!(tone.opened(), 1);

    // A reply that is stopped before its audio is even ready stays silent too.
    let already = AtomicBool::new(true);
    let silent = reply(&w, Some(&already), ms(20));
    assert_eq!((silent.steps.as_slice(), silent.finished), (&["made"][..], false));

    // A stopped reply cannot stretch the tone: it still goes 5 s after the stop.
    assert!(wait_until(ms(8000), || tone.alive() == 0 && w.tone_threads() == 0), "the tone must go after the stop");
    assert!(began.elapsed() >= ms(5000), "the tone went {:?} after the start, before the 5 s were over", began.elapsed());
    println!("a stop during the wait sends no card and plays no sound: ok");
}

/// "a failed voice step gives a silent reply with its card and no other voice"
#[test]
fn a_failed_voice_step_gives_a_silent_reply_with_its_card_and_no_other_voice() {
    // A reply with no sound still hands its card on, with no length.
    let (w, _, _) = warmer(laptop(), BOTH_ON, Timing::LIVE);
    let mut card_ms = None;
    w.speak(None, || Some((Vec::<u8>::new(), 0)), |length| card_ms = Some(length), |levels| assert!(levels.is_empty()));
    assert_eq!(card_ms, Some(0));
    w.settle();

    // The player makes that silent reply itself when the voice step fails, and starts no other voice.
    let player = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/audio.rs")).unwrap();
    assert!(!player.contains("Command::new(\"say\")"), "no other voice may step in");
    let speak = &player[player.find("pub fn speak_macos_with_levels").unwrap()..];
    let (failed, silent) = (speak.find("if !voiced {").expect("the failed step"), speak.find("return Some((Vec::new(), 0));").expect("the silent reply"));
    assert!(failed < silent && silent - failed < 60, "a failed voice step is a silent reply");
    assert!(speak.find("if !tmp.is_file() {").unwrap() < speak.find("Command::new(\"afplay\")").unwrap(), "no sound file, no playback");

    // The voice step reads its files from disk first and only then tries the network, and logs why it failed.
    let (offline, tries) = (player.find("cmd.env(\"HF_HUB_OFFLINE\", \"1\")"), player.find("for online in [false, true]"));
    assert!(offline.is_some() && tries.is_some(), "the first try must not wait on the network");
    assert!(player.contains("Err(why) => eprintln!(\"[voice] online={online}: {why}\")"), "the reason is logged");
    println!("a failed voice step gives a silent reply with its card and no other voice: ok");
}
