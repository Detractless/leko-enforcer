use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use serde_json::Value;

use crate::ui_bridge::rms_to_audio_level;

const TARGET_RATE: u32 = 16_000;
const CHUNK_SAMPLES: usize = 640; // 40 ms at 16 kHz

/// Active push-to-talk microphone capture; dropping it closes the macOS mic stream.
pub struct MicCapture {
    _stream: cpal::Stream,
    samples: Arc<Mutex<Vec<f32>>>,
    active: Arc<AtomicBool>,
}

impl MicCapture {
    /// Open the default input device and stream 40 ms RMS `audio_level` events via `on_level`.
    pub fn start<F>(on_level: F) -> Result<Self, String>
    where
        F: FnMut(Value) + Send + 'static,
    {
        let host = cpal::default_host();
        let device = host
            .default_input_device()
            .ok_or_else(|| "no default input device".to_string())?;
        let config = device
            .default_input_config()
            .map_err(|e| format!("default input config failed: {e}"))?;
        let in_rate = config.sample_rate().0;
        let channels = config.channels() as usize;
        let samples = Arc::new(Mutex::new(Vec::<f32>::new()));
        let active = Arc::new(AtomicBool::new(true));
        let acc = Arc::new(Mutex::new(Vec::<f32>::new()));
        let cb = Arc::new(Mutex::new(on_level));

        let samples_c = Arc::clone(&samples);
        let active_c = Arc::clone(&active);
        let acc_c = Arc::clone(&acc);
        let cb_c = Arc::clone(&cb);
        let err_fn = |err| eprintln!("cpal input error: {err}");

    let stream = match config.sample_format() {
        cpal::SampleFormat::F32 => device.build_input_stream(&config.into(), move |d: &[f32], _| push_mono_16k(d, channels, in_rate, &active_c, &samples_c, &acc_c, &cb_c), err_fn, None),
        cpal::SampleFormat::I16 => device.build_input_stream(&config.into(), move |d: &[i16], _| { let f: Vec<f32> = d.iter().map(|&s| s as f32 / 32768.0).collect(); push_mono_16k(&f, channels, in_rate, &active_c, &samples_c, &acc_c, &cb_c); }, err_fn, None),
        cpal::SampleFormat::U16 => device.build_input_stream(&config.into(), move |d: &[u16], _| { let f: Vec<f32> = d.iter().map(|&s| (s as f32 - 32768.0) / 32768.0).collect(); push_mono_16k(&f, channels, in_rate, &active_c, &samples_c, &acc_c, &cb_c); }, err_fn, None),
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
}

fn push_mono_16k<F>(
    data: &[f32],
    channels: usize,
    in_rate: u32,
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
    let resampled = if in_rate == TARGET_RATE {
        mono
    } else {
        let ratio = in_rate as f64 / TARGET_RATE as f64;
        let out_len = ((mono.len() as f64) / ratio).floor() as usize;
        let mut out = Vec::with_capacity(out_len);
        for i in 0..out_len {
            let idx = ((i as f64) * ratio) as usize;
            if idx < mono.len() {
                out.push(mono[idx]);
            }
        }
        out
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

/// Normalize quiet 16 kHz speech toward target RMS (~0.08) with gain cap 8.0 and peak clamp.
pub fn normalize_quiet_speech(pcm: &mut [f32]) {
    if pcm.is_empty() { return; }
    let rms = (pcm.iter().map(|&s| s * s).sum::<f32>() / pcm.len() as f32).sqrt();
    if rms > 0.001 && rms < 0.06 {
        let gain = (0.08 / rms).min(8.0);
        for s in pcm.iter_mut() { *s = (*s * gain).clamp(-0.98, 0.98); }
    }
}

/// Write 16 kHz mono f32 PCM as a 16-bit signed LE WAV file.
pub fn write_wav_16k_mono(path: &Path, pcm: &[f32]) -> Result<(), String> {
    let data_bytes = (pcm.len() * 2) as u32;
    let mut f = File::create(path).map_err(|e| format!("create wav failed: {e}"))?;
    let mut hdr = Vec::with_capacity(44);
    hdr.extend_from_slice(b"RIFF");
    hdr.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    hdr.extend_from_slice(b"WAVEfmt ");
    hdr.extend_from_slice(&16u32.to_le_bytes());
    hdr.extend_from_slice(&1u16.to_le_bytes());
    hdr.extend_from_slice(&1u16.to_le_bytes());
    hdr.extend_from_slice(&TARGET_RATE.to_le_bytes());
    hdr.extend_from_slice(&(TARGET_RATE * 2).to_le_bytes());
    hdr.extend_from_slice(&2u16.to_le_bytes());
    hdr.extend_from_slice(&16u16.to_le_bytes());
    hdr.extend_from_slice(b"data");
    hdr.extend_from_slice(&data_bytes.to_le_bytes());
    f.write_all(&hdr).map_err(|e| e.to_string())?;
    for &s in pcm {
        let clamped = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
        f.write_all(&clamped.to_le_bytes()).map_err(|e| e.to_string())?;
    }
    Ok(())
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

fn run_with_timeout(mut cmd: std::process::Command, timeout_ms: u64, label: &str, cancel: Option<&AtomicBool>) -> Result<std::process::Output, String> {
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
        return false;
    };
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
    run_with_timeout(cmd, 20_000, "ptts", cancel)
        .map(|o| o.status.success() && out_wav.is_file())
        .unwrap_or(false)
}

/// Synthesize Maeve ("Zoey" via exits-when-idle `ptts`, or macOS `say` fallback) to a temp WAV,
/// call `on_ready(duration_ms)`, stream 40 ms RMS `audio_level` events during `afplay`, and delete the WAV.
#[cfg(target_os = "macos")]
pub fn speak_macos_with_levels<R, F>(text: &str, stamp: u64, cancel: Option<&AtomicBool>, mut on_ready: R, mut on_level: F) -> Result<u64, String>
where R: FnMut(u64), F: FnMut(Value) {
    let tmp = std::env::temp_dir().join(format!("leko-tts-{}-{}.wav", std::process::id(), stamp));
    let ok = synthesize_ptts_zoey_wav(text, &tmp, cancel)
        || (!cancel.is_some_and(|c| c.load(Ordering::Relaxed))
            && std::process::Command::new("say")
                .args(["-o", &tmp.to_string_lossy(), "--data-format=LEI16@16000", text])
                .status()
                .map(|s| s.success() && tmp.is_file())
                .unwrap_or(false));
    if !ok || cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
        let _ = std::fs::remove_file(&tmp);
        return Ok(0);
    }
    let (pcm, sr) = read_wav_pcm(&tmp).unwrap_or_default();
    let levels = crate::ui_bridge::sample_pcm_rms_levels(&pcm, sr.max(16_000), 0.15);
    let duration_ms = ((pcm.len() as u64) * 1000) / (sr.max(16_000) as u64);
    on_ready(duration_ms);
    let mut child = std::process::Command::new("afplay")
        .arg(&tmp)
        .spawn()
        .map_err(|e| format!("afplay failed: {e}"))?;
    for lvl in levels {
        if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
            let _ = child.kill();
            break;
        }
        if child.try_wait().ok().flatten().is_some() { break; }
        on_level(lvl);
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
    let _ = child.wait();
    let _ = std::fs::remove_file(&tmp);
    Ok(duration_ms)
}

/// Run `sherpa-onnx-offline` on a 16 kHz mono buffer via a short-lived temp WAV and parse JSON `text`.
pub fn run_sherpa_offline(model_dir: &Path, audio_16k: &[f32], stamp: u64) -> Result<String, String> {
    run_sherpa_offline_cancellable(model_dir, audio_16k, stamp, None)
}

/// Cancellable variant of [`run_sherpa_offline`]; kills `sherpa-onnx-offline` if `cancel` is set.
pub fn run_sherpa_offline_cancellable(model_dir: &Path, audio_16k: &[f32], stamp: u64, cancel: Option<&AtomicBool>) -> Result<String, String> {
    if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
        return Err("sherpa-onnx-offline cancelled".to_string());
    }
    if audio_16k.is_empty() {
        return Ok(String::new());
    }
    let bin = std::env::var_os("LEKO_STT_WORKER_BIN")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            let home_bin = std::path::PathBuf::from(
                std::env::var("HOME").unwrap_or_else(|_| ".".to_string()),
            )
            .join("bin/sherpa-onnx-offline");
            if home_bin.is_file() {
                home_bin
            } else {
                std::path::PathBuf::from("sherpa-onnx-offline")
            }
        });
    let tokens = model_dir.join("tokens.txt");
    let encoder = model_dir.join("encoder.onnx");
    let decoder = model_dir.join("decoder.onnx");
    let joiner = model_dir.join("joiner.onnx");
    if !tokens.is_file() || !encoder.is_file() {
        return Err(format!("STT model files missing in {}", model_dir.display()));
    }
    let tmp = std::env::temp_dir().join(format!("leko-stt-{}-{}.wav", std::process::id(), stamp));
    write_wav_16k_mono(&tmp, audio_16k)?;
    let mut cmd = std::process::Command::new(&bin);
    cmd.arg(format!("--tokens={}", tokens.display()))
        .arg(format!("--encoder={}", encoder.display()))
        .arg(format!("--decoder={}", decoder.display()));
    if joiner.is_file() {
        cmd.arg(format!("--joiner={}", joiner.display()));
    }
    cmd.arg(&tmp);
    let out = run_with_timeout(cmd, 15_000, "sherpa-onnx-offline", cancel);
    let _ = std::fs::remove_file(&tmp);
    let out = out?;
    if !out.status.success() {
        return Err(format!("STT binary exited with {}", out.status));
    }
    let combined = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    for line in combined.lines().rev() {
        let trimmed = line.trim();
        if trimmed.starts_with('{') {
            if let Ok(v) = serde_json::from_str::<Value>(trimmed) {
                if let Some(t) = v.get("text").and_then(|s| s.as_str()) {
                    return Ok(t.trim().to_string());
                }
            }
        }
    }
    Ok(String::new())
}
