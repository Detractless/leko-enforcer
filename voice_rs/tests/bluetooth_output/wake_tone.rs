//! AC-003 to AC-006: when the wake tone plays, what it sounds like, and when it stops.

use crate::{device, headset, laptop, ms, reply, setup, wait_until, warmer, BOTH_ON, LAPTOP_MIC};
use leko_voice::bluetooth_output::device_lookup::Snapshot;
use leko_voice::bluetooth_output::wake_tone::{tone_sample, tone_sample_i16, FADE_IN, TONE_HZ, TONE_PEAK};
use leko_voice::bluetooth_output::warm_window::{Phase, Timing, WarmWindow};
use std::time::{Duration, Instant};

fn secs(n: f64) -> Duration {
    Duration::from_millis((n * 1000.0).round() as u64)
}

/// "the wake tone starts at the press only on a bluetooth speaker"
#[test]
fn the_wake_tone_starts_at_the_press_only_on_a_bluetooth_speaker() {
    let with_tone = [
        ("classic Bluetooth headset", headset()),
        ("Bluetooth LE headset", setup(device("Buds LE", b"blea"), device("Buds LE", b"blea"))),
        ("Bluetooth speaker with no mic, laptop mic", setup(device(LAPTOP_MIC, b"bltn"), device("Kitchen Speaker", b"blue"))),
    ];
    for (what, seen) in with_tone {
        let (w, _, tone) = warmer(seen, BOTH_ON, Timing::LIVE);
        assert_eq!((tone.opened(), w.tone_is_on()), (0, false), "{what}: nothing plays before the press");
        w.press();
        assert!(w.tone_is_on(), "{what}: the tone is asked for at the press itself");
        assert!(wait_until(ms(2000), || tone.alive() == 1), "{what}: the tone starts at the press");
        w.release();
        assert_eq!(tone.opened(), 1, "{what}: one stream, not one per step");
        w.settle();
    }

    let mut no_speaker = laptop();
    no_speaker.default_output = None;
    let without_tone = [
        ("laptop speakers", laptop()),
        ("headset mic but laptop speakers", setup(device("Buds", b"blue"), device("MacBook Air Speakers", b"bltn"))),
        ("USB speakers", setup(device(LAPTOP_MIC, b"bltn"), device("USB Speakers", b"usb "))),
        ("HDMI screen", setup(device(LAPTOP_MIC, b"bltn"), device("Screen", b"hdmi"))),
        ("no speaker at all", no_speaker),
        ("unreadable devices", Snapshot::default()),
    ];
    for (what, seen) in without_tone {
        let (w, _, tone) = warmer(seen, BOTH_ON, Timing::LIVE);
        w.press();
        w.release();
        reply(&w, None, ms(5));
        std::thread::sleep(ms(40));
        assert_eq!((tone.opened(), w.tone_threads(), w.tone_is_on()), (0, 0, false), "{what}: no tone stream may be opened");
    }
    println!("the wake tone starts at the press only on a bluetooth speaker: ok");
}

/// "the device check of a press starts no tone, the tone step after the mic does"
#[test]
fn the_device_check_of_a_press_starts_no_tone_and_the_tone_step_after_the_mic_does() {
    let (w, audio, tone) = warmer(headset(), BOTH_ON, Timing::LIVE);
    w.press_check();
    std::thread::sleep(ms(40));
    assert_eq!((tone.opened(), w.tone_threads(), w.tone_is_on()), (0, 0, false), "the check alone plays nothing while the mic opens");
    assert_eq!(w.press_mic().as_deref(), Some(LAPTOP_MIC), "the mic is already picked for the open");
    w.press_tone();
    assert!(w.tone_is_on(), "the tone is asked for right after the mic");
    assert!(wait_until(ms(2000), || tone.alive() == 1), "the tone starts after the mic");
    assert_eq!(audio.checks(), 1, "both steps share one device check");
    w.release();
    assert_eq!(tone.opened(), 1, "one stream for the whole press");
    w.settle();

    let (w, audio, tone) = warmer(laptop(), BOTH_ON, Timing::LIVE);
    w.press_check();
    w.press_tone();
    std::thread::sleep(ms(40));
    assert_eq!((tone.opened(), w.tone_threads(), w.tone_is_on(), audio.checks()), (0, 0, false, 1), "laptop speakers get no tone from either step");
    println!("the device check of a press starts no tone, the tone step after the mic does: ok");
}

/// "the wake tone is a faint 180 hz sine that fades in"
#[test]
fn the_wake_tone_is_a_faint_180_hz_sine_that_fades_in() {
    assert_eq!((TONE_HZ, TONE_PEAK, FADE_IN), (180.0, 0.00025, ms(10)));
    for rate in [16_000u32, 44_100, 48_000] {
        let two_seconds: Vec<f32> = (0..2 * rate as u64).map(|n| tone_sample(n, rate)).collect();
        let fade_len = rate as usize / 100;

        // Never louder than the peak, and it reaches the peak once faded in.
        let loudest = two_seconds.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(loudest <= TONE_PEAK * 1.0001, "{rate} Hz: peak {loudest} is above {TONE_PEAK}");
        assert!(loudest >= TONE_PEAK * 0.98, "{rate} Hz: peak {loudest} never reaches {TONE_PEAK}");

        // The fade in: it starts at zero and stays under a straight ramp for 10 ms, so no click.
        assert_eq!(two_seconds[0], 0.0);
        for (n, s) in two_seconds.iter().take(fade_len).enumerate() {
            let ramp = TONE_PEAK * (n as f32 / fade_len as f32);
            assert!(s.abs() <= ramp + 1e-9, "{rate} Hz: sample {n} is {s}, above the fade ramp {ramp}");
        }

        // Never silence: after the fade every 10 ms block holds real signal.
        for (i, block) in two_seconds[fade_len..].chunks(fade_len).enumerate() {
            let block_peak = block.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            assert!(block_peak >= TONE_PEAK * 0.9, "{rate} Hz: block {i} is close to silence ({block_peak})");
        }

        // 180 Hz: 360 zero crossings a second, with no jump where the phase wraps each second.
        let second = &two_seconds[rate as usize..];
        let crossings = second.windows(2).filter(|p| (p[0] < 0.0) != (p[1] < 0.0)).count();
        assert!((358..=362).contains(&crossings), "{rate} Hz: {crossings} zero crossings in one second, want 360");
        let biggest_step = two_seconds[fade_len..].windows(2).fold(0.0f32, |m, p| m.max((p[1] - p[0]).abs()));
        let smooth_step = TONE_PEAK * (std::f32::consts::TAU * 180.0 / rate as f32);
        assert!(biggest_step <= smooth_step * 1.01, "{rate} Hz: a jump of {biggest_step} would click");

        // On a 16 bit output it is still not silence, and still tiny.
        let as_i16: Vec<i16> = (0..rate as u64).map(|n| tone_sample_i16(n, rate)).collect();
        let loudest_i16 = as_i16.iter().map(|s| s.unsigned_abs()).max().unwrap();
        assert!((7..=9).contains(&loudest_i16), "{rate} Hz: 16 bit peak is {loudest_i16} steps");
    }
    println!("the wake tone is a faint 180 hz sine that fades in: ok");
}

/// "the wake tone stops five seconds after the reply and leaves nothing running"
#[test]
fn the_wake_tone_stops_five_seconds_after_the_reply_and_leaves_nothing_running() {
    // The live times on a made-up clock: press, release, a 4 s reply, then 5 s more.
    let live = Timing::LIVE;
    assert_eq!(live.after_reply, secs(5.0));
    let t0 = Instant::now();
    let at = |s: f64| t0 + secs(s);
    let mut window = WarmWindow::new();
    assert!(window.request(at(0.0), live.cap), "the press starts the tone");
    window.opened(at(0.05));
    assert!(!window.request(at(2.0), live.cap), "the release keeps the same tone");
    assert!(!window.request(at(3.0), live.target + secs(4.0) + live.after_reply), "so does the reply");
    for during in [3.0, 5.0, 6.99] {
        assert!(window.due(at(during)).unwrap() > secs(4.9), "the tone must not stop during thinking or speaking");
    }
    window.release_in(at(7.0), live.after_reply);
    assert!(window.due(at(11.9)).unwrap() > Duration::ZERO, "still on 4.9 s after the reply");
    assert_eq!(window.due(at(12.0)), Some(Duration::ZERO), "due exactly 5 s after the reply");
    // A new press 2 s after the reply keeps the same tone on: no new stream is needed.
    assert!(!window.request(at(9.0), live.cap));
    assert!(window.due(at(12.0)).unwrap() > secs(20.0));
    window.close();
    assert_eq!((window.phase(), window.due(at(13.0))), (Phase::Off, None));

    // The same on real threads with short times.
    let timing = Timing { target: ms(40), after_reply: ms(300), cap: ms(5000) };
    let (w, _, tone) = warmer(headset(), BOTH_ON, timing);
    w.press();
    w.release();
    assert!(wait_until(ms(2000), || tone.alive() == 1));
    std::thread::sleep(ms(100));
    let spoken = reply(&w, None, ms(150));
    assert!(spoken.finished);
    let reply_ended = Instant::now();
    assert_eq!((tone.opened(), tone.alive()), (1, 1), "one tone through thinking and speaking, still on right after the reply");

    // A new press inside the window keeps that same tone on, past the old stop time.
    std::thread::sleep(ms(100));
    w.press();
    std::thread::sleep(ms(400));
    assert_eq!((tone.opened(), tone.alive()), (1, 1), "the press inside the window kept the tone on (500 ms after the reply)");
    let second = reply(&w, None, ms(50));
    assert!(second.finished && second.waited < ms(30), "the follow-up reply starts at once, waited {:?}", second.waited);
    let second_ended = Instant::now();

    // Then it stops by itself, about 300 ms after the last reply, and nothing is left.
    assert!(wait_until(ms(3000), || tone.alive() == 0 && w.tone_threads() == 0), "the tone must stop after the reply");
    let stopped_after = second_ended.elapsed();
    assert!(stopped_after >= ms(280), "the tone stopped {stopped_after:?} after the reply, before the 300 ms were over");
    assert!(reply_ended.elapsed() >= ms(800));
    std::thread::sleep(ms(100));
    assert_eq!((tone.opened(), tone.alive(), w.tone_threads(), w.tone_is_on()), (1, 0, 0, false), "no stream, no thread, nothing pending");
    println!("the wake tone stops five seconds after the reply and leaves nothing running: ok");
}

/// "a turn with no reply still releases the wake tone"
#[test]
fn a_turn_with_no_reply_still_releases_the_wake_tone() {
    // The live times on a made-up clock.
    let live = Timing::LIVE;
    assert_eq!((live.cap, live.after_reply), (secs(30.0), secs(5.0)));
    let t0 = Instant::now();
    let at = |s: f64| t0 + secs(s);

    // Press and release, then nothing: off 30 s after the release.
    let mut window = WarmWindow::new();
    window.request(at(0.0), live.cap);
    window.opened(at(0.05));
    window.request(at(2.0), live.cap);
    assert!(window.due(at(31.9)).unwrap() > Duration::ZERO);
    assert_eq!(window.due(at(32.0)), Some(Duration::ZERO), "due 30 s after the release");

    // A stop or cancel 3 s in: off 5 s later.
    let mut window = WarmWindow::new();
    window.request(at(0.0), live.cap);
    window.opened(at(0.05));
    window.release_in(at(3.0), live.after_reply);
    assert_eq!(window.due(at(8.0)), Some(Duration::ZERO), "due 5 s after the stop");

    // A 40 s hold: the tone lapses at 30 s, the release starts it again with a fresh 30 s cap,
    // and with no reply it is due 30 s after that release.
    let mut window = WarmWindow::new();
    assert!(window.request(at(0.0), live.cap));
    window.opened(at(0.05));
    assert_eq!(window.due(at(30.0)), Some(Duration::ZERO));
    window.close();
    assert!(window.request(at(40.0), live.cap), "the release after a long hold starts the tone again");
    window.opened(at(40.05));
    assert!(window.due(at(69.9)).unwrap() > Duration::ZERO);
    assert_eq!(window.due(at(70.0)), Some(Duration::ZERO), "due 30 s after the release, not later");

    // A stop on a tone that is off does not start anything.
    let mut window = WarmWindow::new();
    window.release_in(at(0.0), live.after_reply);
    assert_eq!((window.phase(), window.due(at(1.0))), (Phase::Off, None));

    // Real threads, short times. Press and release with no reply: off at the cap.
    let timing = Timing { target: ms(40), after_reply: ms(100), cap: ms(400) };
    let (w, _, tone) = warmer(headset(), BOTH_ON, timing);
    w.press();
    std::thread::sleep(ms(100));
    w.release();
    let released = Instant::now();
    assert!(wait_until(ms(3000), || tone.alive() == 0 && w.tone_threads() == 0 && tone.opened() == 1), "the tone must stop without a reply");
    assert!(released.elapsed() >= ms(380), "it stopped {:?} after the release, before the cap", released.elapsed());
    assert!(!w.tone_is_on());

    // An empty reply (nothing to say) lets go after the short time, not the cap.
    let timing = Timing { target: ms(40), after_reply: ms(100), cap: ms(60_000) };
    let (w, _, tone) = warmer(headset(), BOTH_ON, timing);
    w.press();
    w.release();
    assert!(wait_until(ms(2000), || tone.alive() == 1));
    assert!(w.speak(None, || None::<((), u64)>, |_| panic!("no card"), |()| panic!("no sound")).is_none());
    assert!(wait_until(ms(3000), || tone.alive() == 0 && w.tone_threads() == 0), "an empty reply must release the tone");

    // A stop, a cancel or a short tap: off after the short time, although the cap is a minute.
    for step in ["stop while holding", "stop while thinking"] {
        w.press();
        if step == "stop while thinking" {
            w.release();
        }
        assert!(wait_until(ms(2000), || tone.alive() == 1));
        let stopped = Instant::now();
        w.settle();
        assert!(wait_until(ms(3000), || tone.alive() == 0 && w.tone_threads() == 0), "{step}: the tone must stop");
        assert!(stopped.elapsed() >= ms(80), "{step}: it stopped after {:?}, sooner than the 100 ms", stopped.elapsed());
    }
    assert_eq!((tone.alive(), w.tone_threads(), w.tone_is_on()), (0, 0, false));
    println!("a turn with no reply still releases the wake tone: ok");
}
