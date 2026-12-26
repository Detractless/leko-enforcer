//! Bluetooth reply audio: keeps earbuds awake so a reply is heard from its first word.
//!
//! The steps of a turn, in order:
//! - `press_check`: one check of the sound devices. It picks the mic for this press.
//! - the mic opens.
//! - `press_tone`: on a Bluetooth speaker, starts the wake tone. It comes after the mic,
//!   because a headset that is just starting to play holds up the search for the mic.
//! - `release`: keeps the tone on for the thinking time, with a fresh safety cap.
//! - `settle`: a stop or cancel lets the tone go a few seconds later.
//! - `speak`: one check at the reply start, then the reply audio is made, the missing warm-up
//!   is waited out, and only then are the card and the sound started together.
//!
//! Nothing here runs while Leko rests: no stream, no timer, no thread, no device check.

pub mod device_lookup;
pub mod mic_choice;
pub mod wake_tone;
pub mod warm_window;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use device_lookup::{DeviceLookup, Snapshot, SystemAudio};
use wake_tone::{spawn_tone, SystemTone, ToneOutput, ToneShared};
use warm_window::{Phase, Timing};

/// The wait for the earbuds is checked this often, so a stop ends it at once.
const WAIT_SLICE: Duration = Duration::from_millis(10);

/// The two off switches. Each one turns off only its own part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Switches {
    /// `LEKO_BT_MIC=0` turns off the built-in mic rule.
    pub mic: bool,
    /// `LEKO_BT_WARM=0` turns off the wake tone and the wait.
    pub warm: bool,
}

impl Switches {
    /// Reads both switches through `get`. A part is off only when its value is exactly `0`.
    pub fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Switches {
        let on = |key: &str| get(key).map(|value| value.trim() != "0").unwrap_or(true);
        Switches { mic: on("LEKO_BT_MIC"), warm: on("LEKO_BT_WARM") }
    }

    pub fn from_env() -> Switches {
        Switches::from_lookup(|key| std::env::var(key).ok())
    }
}

/// What the last press saw.
#[derive(Default)]
struct PressState {
    mic: Option<String>,
    bluetooth: bool,
}

/// Ties the turn steps to the mic rule, the wake tone and the reply wait.
pub struct Warmer {
    lookup: Arc<dyn DeviceLookup>,
    output: Arc<dyn ToneOutput>,
    switches: Switches,
    timing: Timing,
    shared: Arc<ToneShared>,
    last_press: Mutex<PressState>,
}

/// The one `Warmer` of the voice service, with the real devices and the live timing.
pub fn live() -> &'static Warmer {
    static LIVE: OnceLock<Warmer> = OnceLock::new();
    LIVE.get_or_init(|| Warmer::new(Arc::new(SystemAudio), Arc::new(SystemTone), Switches::from_env(), Timing::LIVE))
}

impl Warmer {
    pub fn new(lookup: Arc<dyn DeviceLookup>, output: Arc<dyn ToneOutput>, switches: Switches, timing: Timing) -> Warmer {
        Warmer { lookup, output, switches, timing, shared: Arc::new(ToneShared::default()), last_press: Mutex::new(PressState::default()) }
    }

    /// Push-to-talk went down, both steps at once: the device check, then the tone.
    pub fn press(&self) {
        self.press_check();
        self.press_tone();
    }

    /// First step of a press: checks the devices and picks the mic. Call it after the old
    /// reply was told to stop and before the mic opens. It starts no sound.
    pub fn press_check(&self) {
        let snapshot = if self.switches.mic || self.switches.warm { self.lookup.snapshot() } else { Snapshot::default() };
        let mic = if self.switches.mic { mic_choice::choose_mic(&snapshot) } else { None };
        let bluetooth = self.switches.warm && snapshot.speaker_is_bluetooth();
        *self.last_press.lock().unwrap_or_else(|p| p.into_inner()) = PressState { mic, bluetooth };
    }

    /// Second step of a press: starts the wake tone on the speaker the check saw. Call it
    /// right after the mic opened, or failed to open.
    pub fn press_tone(&self) {
        let bluetooth = self.last_press.lock().unwrap_or_else(|p| p.into_inner()).bluetooth;
        if bluetooth {
            self.keep_on(self.timing.cap, true, &|| false);
        } else {
            self.let_go(Duration::ZERO, &|| false);
        }
    }

    /// The built-in mic picked for this press, or `None` to record from the system default mic.
    pub fn press_mic(&self) -> Option<String> {
        self.last_press.lock().unwrap_or_else(|p| p.into_inner()).mic.clone()
    }

    /// Push-to-talk came up. No new check: on the speaker the press saw, the tone is kept on
    /// (or started again after a long hold) with a fresh cap, ready for the reply.
    pub fn release(&self) {
        if self.last_press.lock().unwrap_or_else(|p| p.into_inner()).bluetooth {
            self.keep_on(self.timing.cap, false, &|| false);
        }
    }

    /// A stop, a cancel or a press too short to count: the tone goes a few seconds later.
    pub fn settle(&self) {
        self.let_go(self.timing.after_reply, &|| false);
    }

    /// Runs one reply. `make` builds the audio and tells its length in ms (`None`: nothing to
    /// say). `ready` shows the card and `play` plays the sound; both run only after the earbuds
    /// had their warm-up, and neither runs when `cancel` is set first. Returns what `play` gave.
    pub fn speak<A, R>(&self, cancel: Option<&AtomicBool>, make: impl FnOnce() -> Option<(A, u64)>, ready: impl FnOnce(u64), play: impl FnOnce(A) -> R) -> Option<R> {
        let stopped = || cancel.is_some_and(|c| c.load(Ordering::Relaxed));
        let bluetooth = self.switches.warm && self.lookup.snapshot().speaker_is_bluetooth();
        if bluetooth {
            self.keep_on(self.timing.cap, true, &stopped);
        } else {
            self.let_go(Duration::ZERO, &stopped);
        }
        let Some((audio, length_ms)) = make() else {
            if bluetooth {
                self.let_go(self.timing.after_reply, &stopped);
            }
            return None;
        };
        if bluetooth {
            let whole_reply = self.timing.target + Duration::from_millis(length_ms) + self.timing.after_reply;
            self.keep_on(whole_reply.max(self.timing.cap), false, &stopped);
            if !self.wait_for_warm_up(&stopped) {
                return None;
            }
        }
        if stopped() {
            return None;
        }
        ready(length_ms);
        let played = play(audio);
        if bluetooth {
            self.let_go(self.timing.after_reply, &stopped);
        }
        Some(played)
    }

    /// True while the tone is playing or being opened.
    pub fn tone_is_on(&self) -> bool {
        self.shared.lock().phase() != Phase::Off
    }

    /// How many tone threads are alive. Zero while Leko rests.
    pub fn tone_threads(&self) -> usize {
        self.shared.threads.load(Ordering::SeqCst)
    }

    /// Keeps the tone on for `hold` from now and starts its thread when it was off. Nothing
    /// happens when `stopped` is already true, so a stopped reply cannot stretch the tone.
    fn keep_on(&self, hold: Duration, fresh_check: bool, stopped: &dyn Fn() -> bool) {
        let start = {
            let mut window = self.shared.lock();
            if stopped() {
                return;
            }
            if fresh_check {
                window.retry_allowed();
            }
            window.request(Instant::now(), hold)
        };
        self.shared.wake.notify_all();
        if start {
            spawn_tone(&self.shared, &self.output);
        }
    }

    /// Lets a playing tone stop `hold` from now, unless `stopped` says a newer step took over.
    fn let_go(&self, hold: Duration, stopped: &dyn Fn() -> bool) {
        let mut window = self.shared.lock();
        if !stopped() {
            window.release_in(Instant::now(), hold);
        }
        drop(window);
        self.shared.wake.notify_all();
    }

    /// Waits only the warm-up the earbuds still miss, never longer than the target counted
    /// from the start of this wait. Returns false when the reply was stopped meanwhile.
    fn wait_for_warm_up(&self, stopped: &dyn Fn() -> bool) -> bool {
        let began = Instant::now();
        loop {
            if stopped() {
                return false;
            }
            let now = Instant::now();
            let missing = self.shared.lock().missing_wait(now, self.timing.target);
            let nap = missing.min(self.timing.target.saturating_sub(now - began)).min(WAIT_SLICE);
            if nap.is_zero() {
                return true;
            }
            std::thread::sleep(nap);
        }
    }
}
