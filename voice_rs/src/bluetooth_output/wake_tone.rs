//! The wake tone: a 180 Hz sine far too faint to hear, played so Bluetooth earbuds are awake
//! before the reply starts. It runs on its own short-lived thread, because opening a Bluetooth
//! output can be slow and must never hold up the mic. The thread exits when the warm window
//! says stop, so nothing of this feature is left while Leko rests.

use std::any::Any;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use super::warm_window::WarmWindow;

pub const TONE_HZ: f64 = 180.0;
pub const TONE_PEAK: f32 = 0.00025;
pub const FADE_IN: Duration = Duration::from_millis(10);

/// Sample number `n` of the tone at `rate` samples per second. It fades in over 10 ms so it
/// starts without a click, and it is never louder than `TONE_PEAK`.
pub fn tone_sample(n: u64, rate: u32) -> f32 {
    let rate = rate.max(1) as f64;
    let seconds = n as f64 / rate;
    let fade = (seconds / FADE_IN.as_secs_f64()).min(1.0);
    let turns = (n % rate as u64) as f64 * TONE_HZ / rate;
    ((turns * std::f64::consts::TAU).sin() * fade * TONE_PEAK as f64) as f32
}

/// The tone as a 16 bit sample. The peak is about 8 steps, so it is not silence there either.
pub fn tone_sample_i16(n: u64, rate: u32) -> i16 {
    (tone_sample(n, rate) * 32767.0).round() as i16
}

/// Something that can play the tone. The returned value keeps it playing until dropped; it is
/// made and dropped on the tone thread.
pub trait ToneOutput: Send + Sync {
    fn open(&self) -> Result<Box<dyn Any>, String>;
}

/// The real output: the Mac's default speaker at the rate it already runs at.
pub struct SystemTone;

impl ToneOutput for SystemTone {
    fn open(&self) -> Result<Box<dyn Any>, String> {
        let device = cpal::default_host().default_output_device().ok_or("no default output device")?;
        let config = device.default_output_config().map_err(|e| format!("output config failed: {e}"))?;
        let (rate, channels) = (config.sample_rate().0, config.channels().max(1) as usize);
        let position = AtomicU64::new(0);
        let on_error = |_err| {};
        let stream = match config.sample_format() {
            cpal::SampleFormat::F32 => device.build_output_stream(&config.into(), move |out: &mut [f32], _| fill(out, channels, &position, |n| tone_sample(n, rate)), on_error, None),
            cpal::SampleFormat::I16 => device.build_output_stream(&config.into(), move |out: &mut [i16], _| fill(out, channels, &position, |n| tone_sample_i16(n, rate)), on_error, None),
            other => return Err(format!("unsupported output format: {other:?}")),
        }
        .map_err(|e| format!("tone stream failed: {e}"))?;
        stream.play().map_err(|e| format!("tone stream play failed: {e}"))?;
        Ok(Box::new(stream))
    }
}

/// Writes the next tone samples into one output buffer, the same value on every channel.
fn fill<T: Copy>(out: &mut [T], channels: usize, position: &AtomicU64, sample: impl Fn(u64) -> T) {
    let first = position.fetch_add((out.len() / channels) as u64, Ordering::Relaxed);
    for (i, frame) in out.chunks_mut(channels).enumerate() {
        frame.fill(sample(first + i as u64));
    }
}

/// The warm window, the signal that wakes the tone thread, and how many tone threads live.
#[derive(Default)]
pub struct ToneShared {
    pub window: Mutex<WarmWindow>,
    pub wake: Condvar,
    pub threads: AtomicUsize,
}

impl ToneShared {
    /// The window, also after a thread died while holding it.
    pub fn lock(&self) -> MutexGuard<'_, WarmWindow> {
        self.window.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// Counts a tone thread for as long as it lives, also when it ends early.
struct Counted<'a>(&'a AtomicUsize);

impl Drop for Counted<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Starts the tone thread. Call it only when `WarmWindow::request` returned true.
pub fn spawn_tone(shared: &Arc<ToneShared>, output: &Arc<dyn ToneOutput>) {
    shared.threads.fetch_add(1, Ordering::SeqCst);
    let (for_thread, tone) = (Arc::clone(shared), Arc::clone(output));
    let started = std::thread::Builder::new().name("leko-bt-wake-tone".to_string()).spawn(move || {
        let _counted = Counted(&for_thread.threads);
        run_tone(&for_thread, tone.as_ref());
    });
    if started.is_err() {
        shared.threads.fetch_sub(1, Ordering::SeqCst);
        shared.lock().failed();
    }
}

/// Opens the tone, keeps it until the window is due, then drops it. A failed or panicking
/// open marks the window as failed and ends at once.
fn run_tone(shared: &ToneShared, output: &dyn ToneOutput) {
    let opened = catch_unwind(AssertUnwindSafe(|| output.open())).unwrap_or_else(|_| Err("tone output panicked".to_string()));
    let mut window = shared.lock();
    let stream = match opened {
        Ok(stream) => stream,
        Err(_) => {
            window.failed();
            return;
        }
    };
    window.opened(Instant::now());
    while let Some(left) = window.due(Instant::now()).filter(|left| !left.is_zero()) {
        window = shared.wake.wait_timeout(window, left).unwrap_or_else(|poisoned| poisoned.into_inner()).0;
    }
    window.close();
    drop(window);
    drop(stream);
}
