use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use serde_json::Value;

use crate::ui_bridge::rms_to_audio_level;
use crate::voice_resample::StreamResampler;

const CHUNK_SAMPLES: usize = 640; // 40 ms at 16 kHz

/// Active push-to-talk microphone capture; dropping it closes the macOS mic stream.
pub struct MicCapture {
    _stream: cpal::Stream,
    samples: Arc<Mutex<Vec<f32>>>,
    active: Arc<AtomicBool>,
}

impl MicCapture {
    /// Open the mic and stream 40 ms RMS `audio_level` events via `on_level`. The mic is the
    /// built-in one when this press picked it (one Bluetooth headset is both mic and speaker),
    /// and the system default mic in every other case or when the picked mic cannot open.
    pub fn start<F>(on_level: F) -> Result<Self, String>
    where
        F: FnMut(Value) + Send + 'static,
    {
        let cb = Arc::new(Mutex::new(on_level));
        let picked = crate::bluetooth_output::live().press_mic().and_then(|name| crate::bluetooth_output::mic_choice::open_named_input(&name));
        if let Some(capture) = picked.and_then(|device| Self::start_on(device, Arc::clone(&cb)).ok()) {
            return Ok(capture);
        }
        let device = cpal::default_host().default_input_device().ok_or_else(|| "no default input device".to_string())?;
        Self::start_on(device, cb)
    }

    fn start_on<F>(device: cpal::Device, cb: Arc<Mutex<F>>) -> Result<Self, String>
    where
        F: FnMut(Value) + Send + 'static,
    {
        let config = device
            .default_input_config()
            .map_err(|e| format!("default input config failed: {e}"))?;
        let in_rate = config.sample_rate().0;
        let channels = config.channels() as usize;
        let samples = Arc::new(Mutex::new(Vec::<f32>::new()));
        let active = Arc::new(AtomicBool::new(true));
        let acc = Arc::new(Mutex::new(Vec::<f32>::new()));

        let samples_c = Arc::clone(&samples);
        let active_c = Arc::clone(&active);
        let acc_c = Arc::clone(&acc);
        // One filter per capture: its history and phase carry across the cpal callbacks.
        let rs_c = Arc::new(Mutex::new(StreamResampler::new(in_rate)));
        let cb_c = Arc::clone(&cb);
        let err_fn = |err| eprintln!("cpal input error: {err}");

    let stream = match config.sample_format() {
        cpal::SampleFormat::F32 => device.build_input_stream(&config.into(), move |d: &[f32], _| push_mono_16k(d, channels, &rs_c, &active_c, &samples_c, &acc_c, &cb_c), err_fn, None),
        cpal::SampleFormat::I16 => device.build_input_stream(&config.into(), move |d: &[i16], _| { let f: Vec<f32> = d.iter().map(|&s| s as f32 / 32768.0).collect(); push_mono_16k(&f, channels, &rs_c, &active_c, &samples_c, &acc_c, &cb_c); }, err_fn, None),
        cpal::SampleFormat::U16 => device.build_input_stream(&config.into(), move |d: &[u16], _| { let f: Vec<f32> = d.iter().map(|&s| (s as f32 - 32768.0) / 32768.0).collect(); push_mono_16k(&f, channels, &rs_c, &active_c, &samples_c, &acc_c, &cb_c); }, err_fn, None),
        other => return Err(format!("unsupported sample format: {other:?}")),
    }
    .map_err(|e| format!("build_input_stream failed: {e}"))?;

        stream
            .play()
            .map_err(|e| format!("mic stream play failed: {e}"))?;

        Ok(Self {
            _stream: stream,
            samples,
            active,
        })
    }

    /// Stop recording, close the mic stream, and return captured 16 kHz mono PCM.
    pub fn stop(self) -> Vec<f32> {
        self.active.store(false, Ordering::SeqCst);
        let guard = self.samples.lock().ok();
        guard.map(|g| g.clone()).unwrap_or_default()
    }

    /// A read-only handle to the 16 kHz sample buffer while it records; the audio callback is
    /// unchanged and stays the only writer.
    pub fn buffer(&self) -> MicSamples {
        MicSamples::new(Arc::clone(&self.samples))
    }
}

/// Read-only view of an append-only 16 kHz sample buffer (the capture's, or a test's).
#[derive(Clone)]
pub struct MicSamples {
    shared: Arc<Mutex<Vec<f32>>>,
}

impl MicSamples {
    pub fn new(shared: Arc<Mutex<Vec<f32>>>) -> MicSamples {
        MicSamples { shared }
    }

    /// Up to `max` samples starting at `from` (fewer, or none, when the buffer is shorter).
    pub fn read_from(&self, from: usize, max: usize) -> Vec<f32> {
        let buf = self.shared.lock().unwrap_or_else(|p| p.into_inner());
        let from = from.min(buf.len());
        buf[from..buf.len().min(from.saturating_add(max))].to_vec()
    }
}

fn push_mono_16k<F>(
    data: &[f32],
    channels: usize,
    resampler: &Mutex<StreamResampler>,
    active: &AtomicBool,
    samples: &Mutex<Vec<f32>>,
    acc: &Mutex<Vec<f32>>,
    cb: &Mutex<F>,
) where
    F: FnMut(Value),
{
    if !active.load(Ordering::Relaxed) || channels == 0 || data.is_empty() {
        return;
    }
    let mut mono = Vec::with_capacity(data.len() / channels + 1);
    for frame in data.chunks(channels) {
        let sum: f32 = frame.iter().copied().sum();
        mono.push(sum / frame.len() as f32);
    }
    let resampled = match resampler.lock() {
        Ok(mut r) => r.push(&mono),
        Err(_) => return,
    };
    if let Ok(mut buf) = samples.lock() {
        buf.extend_from_slice(&resampled);
    }
    if let Ok(mut a) = acc.lock() {
        a.extend_from_slice(&resampled);
        while a.len() >= CHUNK_SAMPLES {
            let chunk: Vec<f32> = a.drain(..CHUNK_SAMPLES).collect();
            let mean_sq = chunk.iter().map(|&s| s * s).sum::<f32>() / chunk.len() as f32;
            let lvl = rms_to_audio_level(mean_sq.sqrt(), 0.06);
            if let Ok(mut f) = cb.lock() {
                f(lvl);
            }
        }
    }
}

/// The gain `normalize_quiet_speech` would apply: 1.0 unless 0.001 < RMS < 0.06.
pub fn quiet_speech_gain(pcm: &[f32]) -> f32 {
    if pcm.is_empty() { return 1.0; }
    let rms = (pcm.iter().map(|&s| s * s).sum::<f32>() / pcm.len() as f32).sqrt();
    if rms > 0.001 && rms < 0.06 { (0.08 / rms).min(8.0) } else { 1.0 }
}

/// Normalize quiet 16 kHz speech toward target RMS (~0.08) with gain cap 8.0 and peak clamp.
/// Returns the gain it applied (1.0 when the turn was left alone).
pub fn normalize_quiet_speech(pcm: &mut [f32]) -> f32 {
    let gain = quiet_speech_gain(pcm);
    if gain != 1.0 {
        for s in pcm.iter_mut() { *s = (*s * gain).clamp(-0.98, 0.98); }
    }
    gain
}

/// Write 16 kHz mono f32 PCM as a 16-bit signed LE WAV file.
pub fn write_wav_16k_mono(path: &Path, pcm: &[f32]) -> Result<(), String> {
    let data_bytes = (pcm.len() * 2) as u32;
    // One buffer and one write: a write per sample cost about 1 s on a 60 s clip.
    let mut wav = Vec::with_capacity(44 + pcm.len() * 2);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&16_000u32.to_le_bytes());
    wav.extend_from_slice(&32_000u32.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in pcm {
        wav.extend_from_slice(&crate::dictation::worker_main::quantize_sample(s).to_le_bytes());
    }
    std::fs::write(path, &wav).map_err(|e| format!("write wav failed: {e}"))
}

/// Read a 16-bit signed LE WAV file into normalized f32 samples and sample rate.
pub fn read_wav_pcm(path: &Path) -> Result<(Vec<f32>, u32), String> {
    let mut buf = Vec::new();
    File::open(path)
        .map_err(|e| format!("open wav failed: {e}"))?
        .read_to_end(&mut buf)
        .map_err(|e| format!("read wav failed: {e}"))?;
    if buf.len() < 44 || &buf[0..4] != b"RIFF" || &buf[8..12] != b"WAVE" {
        return Err("invalid WAV header".to_string());
    }
    let sample_rate = u32::from_le_bytes([buf[24], buf[25], buf[26], buf[27]]);
    let mut pos = 12;
    while pos + 8 <= buf.len() {
        let id = &buf[pos..pos + 4];
        let size = u32::from_le_bytes([buf[pos + 4], buf[pos + 5], buf[pos + 6], buf[pos + 7]]) as usize;
        pos += 8;
        if id == b"data" {
            let end = (pos + size).min(buf.len());
            let mut out = Vec::with_capacity((end - pos) / 2);
            for c in buf[pos..end].chunks_exact(2) {
                let s = i16::from_le_bytes([c[0], c[1]]);
                out.push(s as f32 / 32768.0);
            }
            return Ok((out, sample_rate));
        }
        pos += size + (size % 2);
    }
    Err("no data chunk in WAV".to_string())
}

#[cfg(target_os = "macos")]
fn ptts_python_bin() -> Option<std::path::PathBuf> {
    if let Some(p) = std::env::var_os("LEKO_PTTS_PYTHON") {
        let pb = std::path::PathBuf::from(p);
        if pb.is_file() {
            return Some(pb);
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    let talk_venv = std::path::PathBuf::from(home).join(".t3/scratch/phone-pilot/talk-venv/bin/python");
    talk_venv.is_file().then_some(talk_venv)
}

pub(crate) fn run_with_timeout(mut cmd: std::process::Command, timeout_ms: u64, label: &str, cancel: Option<&AtomicBool>) -> Result<std::process::Output, String> {
    cmd.stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| format!("{label} spawn failed: {e}"))?;
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(timeout_ms);
    loop {
        if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
            let _ = child.kill(); let _ = child.wait();
            return Err(format!("{label} cancelled"));
        }
        match child.try_wait() {
            Ok(Some(_)) => return child.wait_with_output().map_err(|e| format!("{label} output failed: {e}")),
            Ok(None) if std::time::Instant::now() >= deadline => {
                let _ = child.kill(); let _ = child.wait();
                return Err(format!("{label} timeout ({timeout_ms}ms)"));
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(20)),
            Err(e) => return Err(format!("{label} wait failed: {e}")),
        }
    }
}

#[cfg(target_os = "macos")]
fn synthesize_ptts_zoey_wav(text: &str, out_wav: &Path, cancel: Option<&AtomicBool>) -> bool {
    let Some(py) = ptts_python_bin() else {
        eprintln!("[voice] no Python program for the voice step");
        return false;
    };
    // The voice files are on disk after the first use, so the first try never waits on the network.
    for online in [false, true] {
        match voice_step(&py, text, out_wav, online, cancel) {
            Ok(()) => return true,
            Err(_) if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) => return false,
            Err(why) => eprintln!("[voice] online={online}: {why}"),
        }
    }
    false
}

/// One run of the voice step. Its failure reason goes back to the caller, never the sentence itself.
#[cfg(target_os = "macos")]
fn voice_step(py: &Path, text: &str, out_wav: &Path, online: bool, cancel: Option<&AtomicBool>) -> Result<(), String> {
    let script = r#"import sys, wave, numpy as np, ptts
text, out = sys.argv[1], sys.argv[2]
tts = ptts.TTS("hf://gradium/phonon-31m-en", lang="en", quant="f32", voice_catalog="hf://gradium/phonon-voices")
pcm = np.asarray(tts.synth(text, voice="Zoey"), dtype=np.float32).reshape(-1)
sr = int(getattr(tts, "sample_rate", 24000) or 24000)
i16 = (np.clip(pcm, -1.0, 1.0) * 32767.0).astype("<i2")
with wave.open(out, "wb") as w:
    w.setnchannels(1); w.setsampwidth(2); w.setframerate(sr); w.writeframes(i16.tobytes())
"#;
    let mut cmd = std::process::Command::new(py);
    cmd.args(["-c", script, text, &out_wav.to_string_lossy()]);
    if online { cmd.env_remove("HF_HUB_OFFLINE"); } else { cmd.env("HF_HUB_OFFLINE", "1"); }
    let out = run_with_timeout(cmd, 20_000, "ptts", cancel)?;
    if out.status.success() && out_wav.is_file() {
        return Ok(());
    }
    let errors = String::from_utf8_lossy(&out.stderr);
    let last: String = errors.lines().last().unwrap_or("no error text").chars().take(200).collect();
    Err(format!("ptts ended with {}: {last}", out.status))
}

/// Synthesize Maeve ("Zoey" via exits-when-idle `ptts`) to a temp WAV, call `on_ready(duration_ms)`,
/// stream 40 ms RMS `audio_level` events during `afplay`, and delete the WAV. No other voice steps in:
/// when the voice step fails the reply is silent, and `on_ready(0)` still shows its card.
/// On Bluetooth earbuds `bluetooth_output` holds `on_ready` and the sound back until the earbuds are awake.
#[cfg(target_os = "macos")]
pub fn speak_macos_with_levels<R, F>(text: &str, stamp: u64, cancel: Option<&AtomicBool>, mut on_ready: R, mut on_level: F) -> Result<u64, String>
where R: FnMut(u64), F: FnMut(Value) {
    let tmp = std::env::temp_dir().join(format!("leko-tts-{}-{}.wav", std::process::id(), stamp));
    let stopped = || cancel.is_some_and(|c| c.load(Ordering::Relaxed));
    let make = || {
        let voiced = synthesize_ptts_zoey_wav(text, &tmp, cancel);
        if stopped() {
            return None;
        }
        if !voiced {
            return Some((Vec::new(), 0));
        }
        let (pcm, sr) = read_wav_pcm(&tmp).unwrap_or_default();
        let levels = crate::ui_bridge::sample_pcm_rms_levels(&pcm, sr.max(16_000), 0.15);
        Some((levels, ((pcm.len() as u64) * 1000) / (sr.max(16_000) as u64)))
    };
    let mut duration_ms = 0;
    let play = |levels: Vec<Value>| -> Result<(), String> {
        if !tmp.is_file() {
            return Ok(()); // a silent reply has no sound to play
        }
        let mut child = std::process::Command::new("afplay").arg(&tmp).spawn().map_err(|e| format!("afplay failed: {e}"))?;
        for lvl in levels {
            if stopped() {
                let _ = child.kill();
                break;
            }
            if child.try_wait().ok().flatten().is_some() { break; }
            on_level(lvl);
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
        let _ = child.wait();
        Ok(())
    };
    let played = crate::bluetooth_output::live().speak(cancel, make, |ms| { duration_ms = ms; on_ready(ms) }, play);
    let _ = std::fs::remove_file(&tmp);
    played.unwrap_or(Ok(())).map(|()| duration_ms)
}
