//! One hold that interrupts: the pill sends `stop` and, in the same press, `ptt_start`. The old
//! reply must end, the wake tone must stay on for the new turn, the laptop mic must still be
//! picked, and nothing may be left running after a quick tap.

use crate::{headset, ms, reply, wait_until, warmer, BOTH_ON, LAPTOP_MIC};
use leko_voice::bluetooth_output::warm_window::{Timing, WarmWindow};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

#[test]
fn a_stop_followed_at_once_by_a_press_keeps_the_wake_tone_on_for_the_new_turn() {
    // The live times on a made-up clock: a reply is speaking, then stop and press at 10 s.
    let live = Timing::LIVE;
    let t0 = Instant::now();
    let at = |s: u64| t0 + Duration::from_secs(s);
    let mut window = WarmWindow::new();
    assert!(window.request(at(0), live.cap));
    window.opened(at(0) + ms(50));
    window.release_in(at(10), live.after_reply);
    assert!(!window.request(at(10), live.cap), "the press right behind the stop keeps the same tone, no new stream");
    assert_eq!(window.missing_wait(at(10), live.target), Duration::ZERO, "the earbuds are awake: the next reply waits 0 ms");
    assert!(window.due(at(15)).unwrap() >= Duration::from_secs(25), "the 5 s of the stop must not end the tone under the new hold");
    assert_eq!(window.due(at(40)), Some(Duration::ZERO), "the new hold has its own 30 s cap");

    // The same on real threads with short times: an old reply is playing when both arrive.
    let timing = Timing { target: ms(40), after_reply: ms(150), cap: ms(5000) };
    let (w, audio, tone) = warmer(headset(), BOTH_ON, timing);
    w.press();
    w.release();
    assert!(wait_until(ms(2000), || tone.alive() == 1));
    let cancel = AtomicBool::new(false);
    let playing = AtomicBool::new(false);
    let checks_before = audio.checks();
    std::thread::scope(|scope| {
        let old = scope.spawn(|| {
            w.speak(Some(&cancel), || Some(((), 4000)), |_| {}, |()| {
                playing.store(true, Ordering::SeqCst);
                let began = Instant::now();
                while !cancel.load(Ordering::SeqCst) && began.elapsed() < ms(4000) {
                    std::thread::sleep(ms(2));
                }
                began.elapsed()
            })
        });
        assert!(wait_until(ms(2000), || playing.load(Ordering::SeqCst)), "the old reply is speaking");

        // What the voice service does for `stop` and then `ptt_start`, back to back.
        let pressed = Instant::now();
        cancel.store(true, Ordering::SeqCst);
        w.settle();
        w.press();
        let spoke_for = old.join().unwrap().expect("the old reply was already playing");
        assert!(spoke_for < ms(2000), "the stop ends the old reply at once, it played {spoke_for:?}");
        assert!(pressed.elapsed() < ms(500), "stop then press does not wait on the old reply");
    });
    assert_eq!(w.press_mic().as_deref(), Some(LAPTOP_MIC), "the new press still records from the laptop mic");
    assert_eq!(audio.checks() - checks_before, 2, "one device check for the old reply, one for the new press");

    // The stopped reply's own ending and the stop's short window must not cut the tone.
    std::thread::sleep(ms(400));
    assert_eq!((tone.opened(), tone.alive()), (1, 1), "400 ms later (stop window is 150 ms) the same tone is still on");
    w.release();
    let next = reply(&w, None, ms(50));
    assert!(next.finished && next.waited < ms(30), "the new reply starts at once, it waited {:?}", next.waited);
    assert_eq!(next.steps, ["made", "card", "sound"]);
    assert!(wait_until(ms(3000), || tone.alive() == 0 && w.tone_threads() == 0), "the tone stops after the new reply");
    assert_eq!((tone.opened(), w.tone_is_on()), (1, false), "one stream for the whole exchange, nothing pending");
    println!("a stop followed at once by a press keeps the wake tone on for the new turn: ok");
}

#[test]
fn a_quick_tap_on_a_speaking_reply_leaves_no_tone_and_no_thread_behind() {
    let timing = Timing { target: ms(40), after_reply: ms(150), cap: ms(5000) };
    let (w, _, tone) = warmer(headset(), BOTH_ON, timing);
    w.press();
    w.release();
    assert!(wait_until(ms(2000), || tone.alive() == 1));
    // A tap sends stop, ptt_start and ptt_cancel: settle, press, settle.
    let tapped = Instant::now();
    w.settle();
    w.press();
    w.settle();
    assert_eq!((tone.opened(), tone.alive()), (1, 1), "the tap opens no second stream");
    assert!(wait_until(ms(3000), || tone.alive() == 0 && w.tone_threads() == 0), "the tone goes after the tap");
    let gone_after = tapped.elapsed();
    assert!(gone_after >= ms(130) && gone_after < ms(2000), "the tone went {gone_after:?} after the tap, not at the 5 s cap of a hold");
    assert!(!w.tone_is_on());
    println!("a quick tap on a speaking reply leaves no tone and no thread behind: ok");
}

#[test]
fn stop_and_press_run_in_an_order_that_cannot_lose_the_new_recording() {
    let main = include_str!("../../src/main.rs");
    let cut = |from: &str, to: &str| {
        let start = main.find(from).unwrap_or_else(|| panic!("{from} is missing"));
        &main[start..start + main[start..].find(to).unwrap_or_else(|| panic!("{to} is missing"))]
    };
    let ordered = |text: &str, steps: &[&str], what: &str| {
        let mut last = 0;
        for step in steps {
            let found = text[last..].find(step).unwrap_or_else(|| panic!("{what}: `{step}` is missing or out of order"));
            last += found + step.len();
        }
    };

    // A stop ends the turn, the speech and any open mic, and never waits.
    let stop = cut("\"ptt_cancel\" | \"stop\" =>", "\"ptt_end\" =>");
    ordered(stop, &["silence(Silence::Stop", "live())", "hold_feed = None", "cap.stop()", "event_state(\"idle\""], "stop");
    // The silence step itself: turn, speech, then the tone, then the context. It never waits.
    let conversation = include_str!("../../src/conversation/pill_actions.rs");
    // Only the body of `silence`, up to its closing brace (open_hold now sits right after it).
    let start = conversation.find("pub fn silence").expect("silence");
    let silence = &conversation[start..start + conversation[start..].find("\n}\n").expect("end of silence")];
    ordered(silence, &["runner.cancel()", "speech_cancel.store(true", "warmer.settle()", "conv.hush()", "conv.reset()"], "silence");
    assert!(!silence.contains("sleep") && !silence.contains("join"), "silence must not wait");
    assert!(!stop.contains("sleep") && !stop.contains("join"), "a stop must not wait, the press right behind it opens the mic");

    // The press ends the old turn again, checks the devices, then opens the mic before all else.
    // The wake tone starts only after the mic: a headset that is starting to play holds up the mic.
    let press = cut("\"ptt_start\" =>", "\"ptt_cancel\" | \"stop\" =>");
    ordered(
        press,
        &["runner.cancel()", "speech_cancel.store(true", "live().press_check()", "prev.stop()", "MicCapture::start", "live().press_tone()", "open_hold(", "prespawn_on_ptt_start", "stream_feed::start"],
        "ptt_start",
    );
    assert!(!press.contains("live().press()"), "the press must not start the tone before the mic is open");
    let before_mic = &press[..press.find("MicCapture::start").unwrap()];
    assert!(!before_mic.contains("sleep"), "nothing waits between the press and the open mic");
    // open_hold (39d79f3): the mic opens, `listening` goes out, and only then do the workers warm.
    let hold = &conversation[conversation.find("pub fn open_hold").expect("open_hold")..];
    let hold = &hold[..hold.find("\n}\n").expect("end of open_hold")];
    ordered(hold, &["open_mic()", "event_state(\"listening\"", "warm(mic"], "open_hold");
    assert!(!hold[..hold.find("event_state(\"listening\"").unwrap()].contains("sleep"), "nothing waits before listening");

    // The old reply stops playing within one 40 ms level step.
    let audio = include_str!("../../src/audio.rs");
    let play = &audio[audio.find("Command::new(\"afplay\")").expect("afplay")..];
    ordered(play, &["if stopped() {", "child.kill()", "from_millis(40)"], "playback");
    println!("stop and press run in an order that cannot lose the new recording: ok");
}
