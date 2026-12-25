use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::dialog::actions::turn_clock::{SystemTurnClock, TurnClock};
use crate::dialog::setup::AppCatalog;
use crate::dialog::spec;

pub const DEFAULT_TTL_SECS: u64 = 50;
/// How long a question with buttons stays answerable after its reply.
pub const QUESTION_TTL_SECS: u64 = 900;

/// In-RAM multi-turn context. Every reply restarts the 50 second timer; when it runs out the
/// waiting question and an unapplied draft are dropped.
#[derive(Debug, Clone)]
pub struct TurnContext {
    pub last_assistant_reply: String,
    pub last_entities: BTreeMap<String, String>,
    /// The open thread's history and dialogue frame.
    pub dialog: crate::dialog::Dialog,
    /// The last few messages, for a picked cloud model.
    pub talk: crate::harness::talk_memory::Talk,
    /// The clock every turn reads; tests pass a scripted one.
    pub clock: Arc<dyn TurnClock>,
    /// The installed apps, scanned off the turn path.
    pub apps: AppCatalog,
    /// How many reply turns this thread has had; the decision log's `turn_id`.
    pub turn_count: u64,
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
            dialog: crate::dialog::Dialog::default(),
            talk: Default::default(),
            clock: Arc::new(SystemTurnClock),
            apps: AppCatalog::default(),
            turn_count: 0,
            expires_at: None,
            ttl,
        }
    }

    pub fn note_reply(&mut self, reply: &str, now: Instant) {
        self.last_assistant_reply = reply.to_string();
        let ttl = if self.dialog.frame.open.is_some() { Duration::from_secs(QUESTION_TTL_SECS) } else { self.ttl };
        self.expires_at = Some(now + ttl);
    }

    /// Whole seconds left before the open question expires; None when no question is open.
    pub fn question_secs_left(&self) -> Option<u64> {
        self.dialog.frame.open.as_ref()?;
        let left = self.expires_at?.saturating_duration_since(self.clock.instant());
        Some(left.as_secs())
    }

    pub fn is_expired(&self, now: Instant) -> bool {
        self.expires_at.map(|e| now >= e).unwrap_or(false)
    }

    pub fn expire_if_needed(&mut self, now: Instant) -> bool {
        if self.is_expired(now) {
            self.last_assistant_reply.clear();
            self.last_entities.clear();
            let was_open = self.dialog.frame.open.is_some();
            self.dialog.frame.expire();
            self.expires_at = None;
            if was_open {
                // The pill still shows the dead buttons until an empty footer replaces them.
                spec::set_footer(spec::empty_footer());
            }
            crate::dialog::rule_form::payload::set(None);
            return true;
        }
        false
    }
}

/// Atomically append one JSON line to `decision_log.jsonl`.
pub fn append_decision_log(path: &Path, entry: &Value) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut line = serde_json::to_string(&json!(entry)).map_err(|e| e.to_string())?;
    // A torn last line must not swallow this row: start it on a new line.
    let torn = (|| {
        use std::io::{Read, Seek, SeekFrom};
        let mut old = fs::File::open(path).ok()?;
        let len = old.metadata().ok()?.len().checked_sub(1)?;
        old.seek(SeekFrom::Start(len)).ok()?;
        let mut last = [0u8; 1];
        old.read_exact(&mut last).ok()?;
        Some(last[0] != b'\n')
    })();
    if torn == Some(true) {
        line.insert(0, '\n');
    }
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    writeln!(file, "{line}").map_err(|e| e.to_string())?;
    file.flush().map_err(|e| e.to_string())
}

fn extract_domain(text: &str) -> Option<String> {
    let lower = text.to_lowercase();
    for tok in lower.split_whitespace() {
        let clean = tok.trim_matches(|c: char| !c.is_alphanumeric() && c != '.' && c != '-');
        if clean.contains('.') && !clean.ends_with('.') && clean.len() > 3 {
            return Some(clean.to_string());
        }
    }
    for (kw, dom) in [
        ("reddit", "reddit.com"),
        ("youtube", "youtube.com"),
        ("twitter", "x.com"),
        ("instagram", "instagram.com"),
        ("tiktok", "tiktok.com"),
        ("hacker news", "news.ycombinator.com"),
    ] {
        if lower.contains(kw) {
            return Some(dom.to_string());
        }
    }
    None
}

fn update_pill_config(path: &Path, lower: &str) -> Option<String> {
    if path.as_os_str().is_empty() {
        return None;
    }
    let mut cfg: Value = fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .filter(|v: &Value| v.is_object())
        .unwrap_or_else(|| json!({"theme":"dark","anchor":"bottom-center","quiet_timer":false,"threshold_minutes":10}));
    let mut msg = None;
    if lower.contains("light mode") || lower.contains("light theme") || lower.contains("light pill") {
        cfg["theme"] = json!("light");
        msg = Some(spec::say("pill.theme_light", &[]));
    } else if lower.contains("dark mode") || lower.contains("dark theme") || lower.contains("dark pill") {
        cfg["theme"] = json!("dark");
        msg = Some(spec::say("pill.theme_dark", &[]));
    } else if lower.contains("quiet timer") {
        let on = !lower.contains("off") && !lower.contains("disable");
        cfg["quiet_timer"] = json!(on);
        msg = Some(spec::say(if on { "pill.quiet_timer_on" } else { "pill.quiet_timer_off" }, &[]));
    } else {
        for (phrase, corner) in [
            ("top left", "top-left"), ("top right", "top-right"), ("top center", "top-center"),
            ("bottom left", "bottom-left"), ("bottom right", "bottom-right"), ("bottom center", "bottom-center"),
        ] {
            if lower.contains(phrase) {
                cfg["anchor"] = json!(corner);
                msg = Some(spec::say("pill.anchor_moved", &[("corner", phrase)]));
                break;
            }
        }
    }
    if msg.is_some() {
        if let Some(p) = path.parent() { let _ = fs::create_dir_all(p); }
        let tmp = path.with_extension("tmp");
        if fs::write(&tmp, cfg.to_string()).is_ok() {
            let _ = fs::rename(&tmp, path);
        }
    }
    msg
}

/// Execute real `leko-core` `rules.json`, `pass_state`, `usage_state`, or `pill-config.json` commands.
pub fn execute_core_command(
    predicted: &str,
    normalized: &str,
    rules_path: &Path,
    pill_config_path: &Path,
) -> Option<String> {
    if rules_path.as_os_str().is_empty() && pill_config_path.as_os_str().is_empty() {
        return None;
    }
    let lower = normalized.to_lowercase();
    if predicted == "change_state" {
        if let Some(reply) = update_pill_config(pill_config_path, &lower) {
            return Some(reply);
        }
        if rules_path.as_os_str().is_empty() {
            return None;
        }
        // Every rule change goes through core's seal gate and pass functions at the real time.
        return crate::seal_gate::run(&lower, extract_domain(&lower), rules_path);
    }
    if predicted == "inspect_state" && !rules_path.as_os_str().is_empty() {
        if let Some(reply) = crate::custom_rules::list(&lower, rules_path) {
            return Some(reply);
        }
        let store = match crate::seal_gate::load_rules(rules_path) {
            Ok(store) => store,
            Err(reply) => return Some(reply),
        };
        let pass_path = leko_core::services::pass_state::state_path(rules_path);
        let ps = leko_core::services::pass_state::load(&pass_path).unwrap_or_default();
        let active: Vec<&str> = store.rules.iter().filter(|r| r.enabled).map(|r| r.name.as_str()).collect();
        if lower.contains("pass") {
            let count = ps.passes.len() as u64;
            return Some(crate::dialog::spec::spec_wording::counts::say_counted("pass.count", count, &[("count", &count.to_string())]));
        }
        // The count is every saved rule, on or off; only the names are the ones that are on.
        if store.rules.is_empty() {
            return Some(spec::say("status.list_none_plain", &[]));
        }
        let count = if store.rules.len() == 1 {
            spec::say("status.count_one", &[])
        } else {
            spec::say("status.count_many", &[("n", &store.rules.len().to_string())])
        };
        if active.is_empty() {
            return Some(spec::say("status.list_all_off", &[("count", &count)]));
        }
        return Some(spec::say("status.list_header", &[("count", &count), ("items", &active.join(", "))]));
    }
    None
}
