use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::spoken_to_written::normalize_written_text;

pub const DEFAULT_TTL_SECS: u64 = 50;

/// In-RAM multi-turn context with 45-60s TTL after Maeve finishes speaking.
#[derive(Debug, Clone)]
pub struct TurnContext {
    pub last_assistant_reply: String,
    pub last_entities: BTreeMap<String, String>,
    pub active_draft: Option<BTreeMap<String, String>>,
    pub pending_action: Option<Value>,
    pub last_verification_style: String,
    expires_at: Option<Instant>,
    ttl: Duration,
}

impl Default for TurnContext {
    fn default() -> Self {
        Self::new(Duration::from_secs(DEFAULT_TTL_SECS))
    }
}

impl TurnContext {
    pub fn new(ttl: Duration) -> Self {
        Self {
            last_assistant_reply: String::new(),
            last_entities: BTreeMap::new(),
            active_draft: None,
            pending_action: None,
            last_verification_style: String::new(),
            expires_at: None,
            ttl,
        }
    }

    pub fn note_reply(&mut self, reply: &str, now: Instant) {
        self.last_assistant_reply = reply.to_string();
        self.expires_at = Some(now + self.ttl);
    }

    pub fn is_expired(&self, now: Instant) -> bool {
        self.expires_at.map(|e| now >= e).unwrap_or(false)
    }

    pub fn expire_if_needed(&mut self, now: Instant) -> bool {
        if self.is_expired(now) {
            self.last_assistant_reply.clear();
            self.last_entities.clear();
            self.active_draft = None;
            self.pending_action = None;
            self.last_verification_style.clear();
            self.expires_at = None;
            return true;
        }
        false
    }
}

/// Guided draft builder pre-filling fields from normalized speech.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DraftStep {
    pub prefilled: BTreeMap<String, String>,
    pub missing: Vec<String>,
    pub ask_seal: bool,
    pub question: Option<String>,
}

pub fn build_draft(
    text: &str,
    extracted: &BTreeMap<String, String>,
    seal_required: bool,
) -> DraftStep {
    let _normalized = normalize_written_text(text);
    let mut prefilled = BTreeMap::new();
    for (k, v) in extracted {
        if !v.trim().is_empty() {
            prefilled.insert(k.clone(), v.clone());
        }
    }
    let mut missing = Vec::new();
    for req in ["target", "duration"] {
        if !prefilled.contains_key(req) {
            missing.push(req.to_string());
        }
    }
    let ask_seal = seal_required && !prefilled.contains_key("seal");
    let question = if !missing.is_empty() {
        Some(format!("What {} should I use?", missing[0]))
    } else if ask_seal {
        Some("Should this be Sealed or Unsealed?".to_string())
    } else {
        None
    };
    DraftStep {
        prefilled,
        missing,
        ask_seal,
        question,
    }
}

pub fn should_verify(
    aborted: bool,
    low_risk: bool,
    high_impact: bool,
    question_phrased: bool,
    vague: bool,
    margin: f64,
) -> bool {
    if aborted || low_risk {
        return false;
    }
    high_impact || question_phrased || vague || margin < 0.20
}

pub fn next_verification_style(ctx: &mut TurnContext) -> (&'static str, &'static str) {
    let (style, text) = match ctx.last_verification_style.as_str() {
        "A" => (
            "B",
            "This action takes effect immediately and cannot be undone, so please tell me to go ahead if you want it.",
        ),
        "B" => (
            "C",
            "Before I carry out this one time action, please confirm that you want me to proceed.",
        ),
        _ => (
            "A",
            "Please confirm that you want me to do this now, since it can only be done once.",
        ),
    };
    ctx.last_verification_style = style.to_string();
    (style, text)
}

/// Atomically append one JSON line to `decision_log.jsonl`.
pub fn append_decision_log(path: &Path, entry: &Value) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let line = serde_json::to_string(&json!(entry)).map_err(|e| e.to_string())?;
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    writeln!(file, "{line}").map_err(|e| e.to_string())?;
    file.flush().map_err(|e| e.to_string())
}
