//! Today's speaker isolation: spawn talk-venv Python with an inline alkove script for each turn.
//! After step 2 this runs only when `LEKO_ISOLATION_NATIVE=0`. The script text is unchanged from
//! the version that lived in `ui_bridge.rs`, so it stays the Python reference for the native path.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// The inline script, byte for byte as it ran from `ui_bridge.rs`.
pub const ISOLATION_SCRIPT: &str = r#"import sys, json, wave, numpy as np, alkove
from pathlib import Path
wav_p, vp_p = sys.argv[1], Path(sys.argv[2])
with wave.open(wav_p, "rb") as w:
    pcm = np.frombuffer(w.readframes(w.getnframes()), dtype="<i2").astype(np.float32) / 32768.0
raw = json.loads(vp_p.read_text("utf-8"))
vp = alkove.Voiceprint.from_json(raw.get("voiceprint", raw))
models = alkove.Models.load(["focus", "cue", "timbre"])
out = np.asarray(alkove.process(models, pcm, rate=16000, focus=False, voiceprint=vp, cue=False, normalize=False).audio, dtype=np.float32).reshape(-1)
rms_in = float(np.sqrt(np.mean(pcm * pcm))) if pcm.size else 0.0
rms_out = float(np.sqrt(np.mean(out * out))) if out.size else 0.0
ratio = rms_out / max(rms_in, 1e-6)
matched = (rms_out >= 0.008) and (ratio >= 0.20)
if matched and out.size:
    for i in range(0, min(out.size, pcm.size), 640):
        co = float(np.sqrt(np.mean(out[i:i+640] ** 2)))
        if co < 0.003:
            out[i:i+640] = 0.0
    i16 = (np.clip(out, -1.0, 1.0) * 32767.0).astype("<i2")
    with wave.open(wav_p, "wb") as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(16000); w.writeframes(i16.tobytes())
print(f"{'MATCH' if matched else 'REJECT'} rms={rms_out:.5f} ratio={ratio:.3f}")
"#;

/// Exits-when-idle `alkove` speaker isolation & verification against `voiceprint.json`.
/// Replaces `pcm_16k` with `alkove`'s isolated audio (stripping other speakers) before STT.
/// Fail-open (`true`) if `voiceprint.json` is absent, `alkove` is unavailable, or check times out (10s).
pub fn isolate_and_verify_speaker(pcm_16k: &mut Vec<f32>, support_dir: &Path) -> bool {
    isolate_and_verify_speaker_cancellable(pcm_16k, support_dir, None)
}

/// Cancellable variant of [`isolate_and_verify_speaker`]; returns `false` and kills `alkove` on cancel.
pub fn isolate_and_verify_speaker_cancellable(
    pcm_16k: &mut Vec<f32>,
    support_dir: &Path,
    cancel: Option<&AtomicBool>,
) -> bool {
    if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
        return false;
    }
    let vp_path = support_dir.join("voiceprint.json");
    if !vp_path.is_file() || pcm_16k.len() < 3_200 {
        return true;
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    let py = std::env::var_os("LEKO_PTTS_PYTHON")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(home).join(".t3/scratch/phone-pilot/talk-venv/bin/python"));
    if !py.is_file() {
        return true;
    }
    let tmp = std::env::temp_dir().join(format!("leko-vp-{}.wav", std::process::id()));
    if crate::audio::write_wav_16k_mono(&tmp, pcm_16k).is_err() {
        return true;
    }
    let script = ISOLATION_SCRIPT;
    let mut cmd = std::process::Command::new(py);
    cmd.args(["-c", script, &tmp.to_string_lossy(), &vp_path.to_string_lossy()])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let Ok(mut child) = cmd.spawn() else {
        let _ = fs::remove_file(&tmp);
        return true;
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let matched = loop {
        if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
            let _ = child.kill();
            let _ = child.wait();
            break false;
        }
        match child.try_wait() {
            Ok(Some(_)) => {
                let out = child.wait_with_output().ok();
                let s = out.map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
                if !s.trim().is_empty() {
                    eprintln!("[leko-voice] alkove {}", s.trim());
                }
                let ok = !s.lines().any(|l| l.starts_with("REJECT"));
                if ok {
                    if let Ok((iso, _)) = crate::audio::read_wav_pcm(&tmp) {
                        if !iso.is_empty() {
                            *pcm_16k = iso;
                        }
                    }
                }
                break ok;
            }
            Ok(None) if std::time::Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                eprintln!("[leko-voice] alkove voiceprint check timed out (10s), failing open");
                break true;
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(20)),
            Err(_) => break true,
        }
    };
    let _ = fs::remove_file(&tmp);
    matched
}
