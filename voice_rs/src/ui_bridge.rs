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

/// Build JSON event lines matching `voice/core/ui_bridge.py`.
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
