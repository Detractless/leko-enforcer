//! Bluetooth reply audio (contract `bluetooth-reply-audio`). No test here opens a real sound
//! stream: the devices and the tone output are stand-ins, and only the read-only device check
//! runs against this Mac.

mod mic_choice;
mod muted_reply;
mod reply_wait;
mod stop_then_press;
mod wake_tone;

use leko_voice::bluetooth_output::device_lookup::{fourcc, transport_from_code, AudioDevice, DeviceLookup, Snapshot, SystemAudio};
use leko_voice::bluetooth_output::wake_tone::ToneOutput;
use leko_voice::bluetooth_output::warm_window::Timing;
use leko_voice::bluetooth_output::{Switches, Warmer};
use std::any::Any;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const BOTH_ON: Switches = Switches { mic: true, warm: true };
pub const LAPTOP_MIC: &str = "MacBook Air Microphone";

pub fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// A device with the transport macOS reports under this four letter code.
pub fn device(name: &str, code: &[u8; 4]) -> AudioDevice {
    AudioDevice { name: name.to_string(), transport: transport_from_code(fourcc(code)) }
}

/// A setup with this default mic and default speaker. The laptop mic is always in the list.
pub fn setup(mic: AudioDevice, speaker: AudioDevice) -> Snapshot {
    let mut inputs = vec![device(LAPTOP_MIC, b"bltn")];
    if mic.name != LAPTOP_MIC {
        inputs.insert(0, mic.clone());
    }
    Snapshot { default_input: Some(mic), default_output: Some(speaker), inputs }
}

/// One Bluetooth headset as both the default mic and the default speaker.
pub fn headset() -> Snapshot {
    setup(device("LEVN LE-HS013 Superior", b"blue"), device("LEVN LE-HS013 Superior", b"blue"))
}

/// The laptop's own mic and speakers.
pub fn laptop() -> Snapshot {
    setup(device(LAPTOP_MIC, b"bltn"), device("MacBook Air Speakers", b"bltn"))
}

/// Stand-in for the device check: answers with a set snapshot and counts each check.
pub struct FakeAudio {
    pub seen: Mutex<Snapshot>,
    pub checks: AtomicUsize,
}

impl FakeAudio {
    pub fn new(seen: Snapshot) -> Arc<FakeAudio> {
        Arc::new(FakeAudio { seen: Mutex::new(seen), checks: AtomicUsize::new(0) })
    }
    pub fn now_sees(&self, seen: Snapshot) {
        *self.seen.lock().unwrap() = seen;
    }
    pub fn checks(&self) -> usize {
        self.checks.load(Ordering::SeqCst)
    }
}

impl DeviceLookup for FakeAudio {
    fn snapshot(&self) -> Snapshot {
        self.checks.fetch_add(1, Ordering::SeqCst);
        self.seen.lock().unwrap().clone()
    }
}

/// Stand-in for the tone output: counts streams opened and streams still alive.
#[derive(Default)]
pub struct FakeTone {
    pub fail: AtomicBool,
    pub panic: AtomicBool,
    pub opened: AtomicUsize,
    pub alive: Arc<AtomicUsize>,
}

struct FakeStream(Arc<AtomicUsize>);

impl Drop for FakeStream {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl FakeTone {
    pub fn opened(&self) -> usize {
        self.opened.load(Ordering::SeqCst)
    }
    pub fn alive(&self) -> usize {
        self.alive.load(Ordering::SeqCst)
    }
}

impl ToneOutput for FakeTone {
    fn open(&self) -> Result<Box<dyn Any>, String> {
        if self.panic.load(Ordering::SeqCst) {
            panic!("stand-in tone output panics");
        }
        if self.fail.load(Ordering::SeqCst) {
            return Err("stand-in tone output cannot open".to_string());
        }
        self.opened.fetch_add(1, Ordering::SeqCst);
        self.alive.fetch_add(1, Ordering::SeqCst);
        Ok(Box::new(FakeStream(Arc::clone(&self.alive))))
    }
}

/// A `Warmer` on stand-in devices.
pub fn warmer(seen: Snapshot, switches: Switches, timing: Timing) -> (Warmer, Arc<FakeAudio>, Arc<FakeTone>) {
    let (audio, tone) = (FakeAudio::new(seen), Arc::new(FakeTone::default()));
    (Warmer::new(audio.clone(), tone.clone(), switches, timing), audio, tone)
}

/// Polls `done` for up to `limit`; true as soon as it holds.
pub fn wait_until(limit: Duration, done: impl Fn() -> bool) -> bool {
    let end = Instant::now() + limit;
    while Instant::now() < end {
        if done() {
            return true;
        }
        std::thread::sleep(ms(2));
    }
    done()
}

/// What one reply did: the steps in order, how long the card waited after the audio was made,
/// how long after the card the sound started, and whether the reply ran to its end.
pub struct Reply {
    pub steps: Vec<&'static str>,
    pub waited: Duration,
    pub card_to_sound: Duration,
    pub finished: bool,
}

/// Runs one reply whose audio is ready at once and plays for `play_for`.
pub fn reply(warmer: &Warmer, cancel: Option<&AtomicBool>, play_for: Duration) -> Reply {
    let steps = Mutex::new(Vec::new());
    let (mut made, mut card, mut sound) = (None, None, None);
    let finished = warmer.speak(
        cancel,
        || {
            steps.lock().unwrap().push("made");
            made = Some(Instant::now());
            Some(((), play_for.as_millis() as u64))
        },
        |_| {
            steps.lock().unwrap().push("card");
            card = Some(Instant::now());
        },
        |()| {
            steps.lock().unwrap().push("sound");
            sound = Some(Instant::now());
            std::thread::sleep(play_for);
        },
    );
    let since = |from: Option<Instant>, to: Option<Instant>| from.zip(to).map(|(a, b)| b - a).unwrap_or_default();
    Reply { steps: steps.into_inner().unwrap(), waited: since(made, card), card_to_sound: since(card, sound), finished: finished.is_some() }
}

/// "each off switch turns off only its own part"
#[test]
fn each_off_switch_turns_off_only_its_own_part() {
    let set = |pairs: &'static [(&'static str, &'static str)]| {
        Switches::from_lookup(move |key| pairs.iter().find(|(k, _)| *k == key).map(|(_, v)| v.to_string()))
    };
    assert_eq!(set(&[]), BOTH_ON, "with nothing set both parts are on");
    assert_eq!(set(&[("LEKO_BT_MIC", "0")]), Switches { mic: false, warm: true });
    assert_eq!(set(&[("LEKO_BT_WARM", "0")]), Switches { mic: true, warm: false });
    assert_eq!(set(&[("LEKO_BT_MIC", "0"), ("LEKO_BT_WARM", "0")]), Switches { mic: false, warm: false });
    assert_eq!(set(&[("LEKO_BT_MIC", "1"), ("LEKO_BT_WARM", "")]), BOTH_ON, "only the value 0 turns a part off");

    // Mic rule off: the headset mic is kept, the tone and the wait still work.
    let (w, _, tone) = warmer(headset(), Switches { mic: false, warm: true }, Timing::LIVE);
    w.press();
    assert_eq!(w.press_mic(), None);
    assert!(wait_until(ms(2000), || tone.opened() == 1), "the tone still starts with the mic rule off");
    w.settle();

    // Tone and wait off: the built-in mic is still picked, no tone, and a cold reply does not wait.
    let (w, _, tone) = warmer(headset(), Switches { mic: true, warm: false }, Timing::LIVE);
    w.press();
    assert_eq!(w.press_mic().as_deref(), Some(LAPTOP_MIC));
    let cold = reply(&w, None, ms(5));
    assert_eq!(cold.steps, ["made", "card", "sound"]);
    assert!(cold.waited < ms(100), "no wait with the tone off, waited {:?}", cold.waited);
    assert_eq!((tone.opened(), w.tone_threads()), (0, 0));

    // Both off: exactly as before this feature. Not even a device check happens.
    let (w, audio, tone) = warmer(headset(), Switches { mic: false, warm: false }, Timing::LIVE);
    w.press();
    w.release();
    let plain = reply(&w, None, ms(5));
    w.settle();
    assert_eq!((w.press_mic(), plain.steps.as_slice(), plain.finished), (None, &["made", "card", "sound"][..], true));
    assert!(plain.waited < ms(100));
    assert_eq!((audio.checks(), tone.opened(), w.tone_threads()), (0, 0, 0));
    println!("each off switch turns off only its own part: ok");
}

/// "a failed check or a failed tone stream never blocks or delays a reply"
#[test]
fn a_failed_check_or_a_failed_tone_stream_never_blocks_or_delays_a_reply() {
    // The check fails: it answers with nothing. Default mic, no tone, no wait.
    let (w, _, tone) = warmer(Snapshot::default(), BOTH_ON, Timing::LIVE);
    w.press();
    w.release();
    let plain = reply(&w, None, ms(5));
    assert_eq!((w.press_mic(), plain.steps.as_slice()), (None, &["made", "card", "sound"][..]));
    assert!(plain.waited < ms(100), "a failed check must not add a wait, waited {:?}", plain.waited);
    assert_eq!((tone.opened(), w.tone_threads()), (0, 0));

    // The tone stream cannot open, or its code panics: the reply plays as today, with no wait.
    for broken in ["fails", "panics"] {
        let (w, _, tone) = warmer(headset(), BOTH_ON, Timing::LIVE);
        tone.fail.store(broken == "fails", Ordering::SeqCst);
        tone.panic.store(broken == "panics", Ordering::SeqCst);
        w.press();
        assert!(wait_until(ms(2000), || w.tone_threads() == 0), "the tone thread ends after a failed open ({broken})");
        assert!(!w.tone_is_on());
        w.release();
        assert_eq!(w.tone_threads(), 0, "a release does not try the broken speaker again ({broken})");
        for _ in 0..2 {
            let began = Instant::now();
            let steps = Mutex::new(Vec::new());
            let done = w.speak(
                None,
                || {
                    // Real speech takes far longer to make than a failed open takes to fail.
                    wait_until(ms(2000), || w.tone_threads() == 0);
                    steps.lock().unwrap().push(("made", began.elapsed()));
                    Some(((), 5))
                },
                |_| steps.lock().unwrap().push(("card", began.elapsed())),
                |()| steps.lock().unwrap().push(("sound", began.elapsed())),
            );
            let steps = steps.into_inner().unwrap();
            assert!(done.is_some() && steps.len() == 3, "the reply still plays ({broken}): {steps:?}");
            assert!(steps[2].1 - steps[0].1 < ms(100), "a broken tone must not add a wait ({broken}): {steps:?}");
        }
        assert_eq!((tone.opened(), tone.alive(), w.tone_threads()), (0, 0, 0));
    }

    // The real check on this Mac answers, quickly, without opening any stream.
    let began = Instant::now();
    let seen = SystemAudio.snapshot();
    let took = began.elapsed();
    assert!(took < ms(2000), "the real device check took {took:?}");
    for found in seen.default_input.iter().chain(seen.default_output.iter()).chain(seen.inputs.iter()) {
        assert!(!found.name.is_empty());
    }
    let again: Vec<Duration> = (0..3).map(|_| { let t = Instant::now(); let _ = SystemAudio.snapshot(); t.elapsed() }).collect();
    println!("real check again: {again:?}");
    println!("real check took {took:?}: mic {:?}, speaker {:?}, {} recording devices", seen.default_input, seen.default_output, seen.inputs.len());
    // The real tone opens on this Mac too (far too faint to hear). A machine with no speaker
    // may refuse it, which is the failure path tested above, so the result is only printed.
    let (t, real_tone) = (Instant::now(), leko_voice::bluetooth_output::wake_tone::SystemTone.open());
    println!("real tone open took {:?}: {}", t.elapsed(), real_tone.as_ref().map(|_| "playing".to_string()).unwrap_or_else(|e| e.clone()));
    std::thread::sleep(ms(300));
    drop(real_tone);
    println!("a failed check or a failed tone stream never blocks or delays a reply: ok");
}

/// "the speaker is checked once per press and reply and never while resting"
#[test]
fn the_speaker_is_checked_once_per_press_and_reply_and_never_while_resting() {
    let timing = Timing { target: ms(40), after_reply: ms(80), cap: ms(3000) };
    let (w, audio, tone) = warmer(laptop(), BOTH_ON, timing);
    assert_eq!(audio.checks(), 0, "nothing is checked or cached at startup");

    // Turn 1 on the laptop speakers: one check at the press, one at the reply start.
    w.press();
    assert_eq!(audio.checks(), 1);
    w.release();
    assert_eq!(audio.checks(), 1, "the release reuses what the press saw");
    reply(&w, None, ms(5));
    assert_eq!(audio.checks(), 2);
    w.settle();
    assert_eq!((audio.checks(), tone.opened()), (2, 0));

    // Earbuds are connected between turns: the next press notices.
    audio.now_sees(headset());
    std::thread::sleep(ms(150));
    assert_eq!(audio.checks(), 2, "nothing is checked while resting");
    w.press();
    assert_eq!(audio.checks(), 3);
    assert!(wait_until(ms(2000), || tone.opened() == 1), "the press noticed the new earbuds");
    assert_eq!(w.press_mic().as_deref(), Some(LAPTOP_MIC));
    w.release();

    // Earbuds are taken out between the press and the reply: the reply start notices.
    audio.now_sees(laptop());
    let after_removal = reply(&w, None, ms(5));
    assert_eq!(audio.checks(), 4);
    assert!(after_removal.waited < ms(30), "no wait for earbuds that are gone, waited {:?}", after_removal.waited);
    assert!(wait_until(ms(2000), || tone.alive() == 0 && w.tone_threads() == 0), "the tone for the removed earbuds is dropped");

    // At rest: no check, no stream, no thread.
    std::thread::sleep(ms(200));
    assert_eq!((audio.checks(), tone.alive(), w.tone_threads(), w.tone_is_on()), (4, 0, 0, false));
    println!("the speaker is checked once per press and reply and never while resting: ok");
}
