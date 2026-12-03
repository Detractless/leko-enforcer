use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

#[cfg(target_os = "macos")]
extern "C" {
    fn proc_pid_rusage(pid: i32, flavor: i32, buffer: *mut u8) -> i32;
}

/// Measure current process physical footprint in bytes (`ri_phys_footprint` on macOS).
pub fn process_phys_footprint_bytes() -> u64 {
    #[cfg(target_os = "macos")]
    {
        let mut buf = [0u8; 296];
        if unsafe { proc_pid_rusage(std::process::id() as i32, 4, buf.as_mut_ptr()) } == 0 {
            if let Ok(bytes) = buf[72..80].try_into() {
                return u64::from_ne_bytes(bytes);
            }
        }
        0
    }
    #[cfg(target_os = "linux")]
    {
        std::fs::read_to_string("/proc/self/status")
            .ok()
            .and_then(|s| {
                s.lines().find_map(|l| {
                    l.strip_prefix("VmRSS:")?
                        .split_whitespace()
                        .next()?
                        .parse::<u64>()
                        .ok()
                        .map(|kb| kb * 1024)
                })
            })
            .unwrap_or(0)
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        0
    }
}

pub fn default_handoff_path() -> PathBuf {
    if let Ok(p) = std::env::var("LEKO_BLOCK_HANDOFF_PATH") {
        if !p.trim().is_empty() {
            return PathBuf::from(p);
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join("Library/Application Support/Leko/block-handoff.json")
}

/// Build JSON event lines for the pill UI.
pub fn event_state(state: &str, label: Option<&str>) -> Value {
    let mut obj = json!({ "type": "state", "state": state });
    if let Some(lbl) = label {
        obj["label"] = json!(lbl);
    }
    obj
}

pub fn event_thinking(query: Option<&str>) -> Value {
    let mut obj = json!({ "type": "state", "state": "thinking" });
    if let Some(q) = query {
        obj["query"] = json!(q);
    }
    obj
}

pub fn event_speaking(text: &str, duration_ms: Option<u64>) -> Value {
    let mut obj = json!({
        "type": "state",
        "state": "speaking",
        "text": text,
        "label": "Maeve Speaking...",
    });
    if let Some(ms) = duration_ms {
        obj["duration_ms"] = json!(ms);
    }
    obj
}

pub fn event_draft(id: &str, name: &str, kind: &str, description: &str, intent: &str) -> Value {
    json!({
        "type": "draft",
        "draft": {
            "id": id,
            "name": name,
            "kind": kind,
            "description": description,
            "intent": intent,
        }
    })
}

pub fn event_reply_card(text: &str) -> Value {
    json!({ "type": "reply_card", "text": text })
}

pub fn event_reset() -> Value {
    json!({ "type": "reset" })
}

pub fn event_card_dismiss() -> Value {
    json!({ "type": "card_dismiss" })
}

/// Map raw RMS amplitude to `[0.0, 1.0]` matching `emit_rms_level` (`floor=0.0008`, `gamma=0.48`).
pub fn rms_to_audio_level(rms: f32, ceiling: f32) -> Value {
    let floor = 0.0008_f32;
    let gamma = 0.48_f32;
    let level = if rms <= floor || ceiling <= floor {
        0.0
    } else {
        let norm = ((rms - floor) / (ceiling - floor)).clamp(0.0, 1.0);
        norm.powf(gamma)
    };
    let rounded = (f64::from(level) * 1000.0).round() / 1000.0;
    json!({ "type": "audio_level", "level": rounded })
}

/// Compute 40ms-window RMS levels over mono PCM samples for TTS waveform animation.
pub fn sample_pcm_rms_levels(pcm: &[f32], sample_rate: u32, ceiling: f32) -> Vec<Value> {
    if pcm.is_empty() || sample_rate == 0 {
        return Vec::new();
    }
    let window = ((sample_rate as usize) * 40 / 1000).max(1);
    pcm.chunks(window)
        .map(|chunk| {
            let sum_sq: f32 = chunk.iter().map(|s| s * s).sum();
            let rms = (sum_sq / chunk.len() as f32).sqrt();
            rms_to_audio_level(rms, ceiling)
        })
        .collect()
}

/// Consume `block-handoff.json` if `event == "block_handoff"` and `id != last_id`.
pub fn consume_block_handoff(path: &Path, last_id: &mut String) -> Option<Value> {
    let raw = fs::read_to_string(path).ok()?;
    let val: Value = serde_json::from_str(&raw).ok()?;
    if val.get("event").and_then(Value::as_str) != Some("block_handoff") {
        return None;
    }
    let id = val.get("id").and_then(Value::as_str)?.to_string();
    if id.is_empty() || id == *last_id {
        return None;
    }
    *last_id = id;
    let _ = fs::remove_file(path);
    Some(val)
}

/// Exits-when-idle `alkove` speaker isolation & verification against `voiceprint.json`.
/// Replaces `pcm_16k` with `alkove`'s isolated audio (stripping other speakers) before STT.
/// Fail-open (`true`) if `voiceprint.json` is absent, `alkove` is unavailable, or check times out (10s).
pub fn isolate_and_verify_speaker(pcm_16k: &mut Vec<f32>, support_dir: &Path) -> bool {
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
    let script = r#"import sys, json, wave, numpy as np, alkove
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
        ci = float(np.sqrt(np.mean(pcm[i:i+640] ** 2)))
        if co < 0.006 or co < 0.15 * ci:
            out[i:i+640] = 0.0
    i16 = (np.clip(out, -1.0, 1.0) * 32767.0).astype("<i2")
    with wave.open(wav_p, "wb") as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(16000); w.writeframes(i16.tobytes())
print(f"{'MATCH' if matched else 'REJECT'} rms={rms_out:.5f} ratio={ratio:.3f}")
"#;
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

pub fn verify_speaker_voiceprint(pcm_16k: &[f32], support_dir: &Path) -> bool {
    let mut buf = pcm_16k.to_vec();
    isolate_and_verify_speaker(&mut buf, support_dir)
}
