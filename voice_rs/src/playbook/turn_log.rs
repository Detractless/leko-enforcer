//! The decision log row of every reply turn. One row per turn: the router's own fields when it
//! ran, plus `v`, `ts_ms`, `turn_id`, `spec_version` and `playbook_id` (empty when the playbook
//! did not answer). Canned greetings and thanks, screen words and guard answers write a row too.
//! Rows written before these keys existed still read, with the new keys empty.

use std::path::Path;

use leko_core::spec_lock;
use serde_json::{json, Map, Value};

use crate::replies::VoiceTurnResult;
use crate::teacher::live_state::counter_file::highest_rated;
use crate::turn_context::{append_decision_log, TurnContext};

pub const ROW_VERSION: u64 = 2;

/// The log of one turn in progress.
pub struct TurnLog {
    pub turn_id: u64,
    /// The playbook entry that answered, empty when none did.
    pub playbook_id: String,
    /// The router's row fields, set once the router has answered.
    pub base: Option<Value>,
    /// Extra fields for the row, such as the Teacher's `prompt_hash`.
    pub extra: Vec<(String, Value)>,
    /// The question that was open when the turn began (a dialogue node id), None when none was.
    pub waiting_question: Option<String>,
}

/// A row as read back, from any version of the log.
#[derive(Debug, PartialEq, Eq)]
pub struct Row {
    pub v: u64,
    pub ts_ms: i64,
    pub turn_id: u64,
    pub spec_version: String,
    pub playbook_id: String,
    pub outcome: String,
}

/// Reads one log line. Missing keys read as version 1 with empty or zero values.
pub fn read_row(line: &str) -> Option<Row> {
    let value: Value = serde_json::from_str(line.trim()).ok()?;
    let text = |key: &str| value.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
    Some(Row {
        v: value.get("v").and_then(Value::as_u64).unwrap_or(1),
        ts_ms: value.get("ts_ms").and_then(Value::as_i64).unwrap_or(0),
        turn_id: value.get("turn_id").and_then(Value::as_u64).unwrap_or(0),
        spec_version: text("spec_version"),
        playbook_id: text("playbook_id"),
        outcome: text("outcome"),
    })
}

/// The highest turn id the files on disk know of, so numbering goes on after a restart: the whole
/// decision log (a half written line reads as nothing) and the turns the ratings already took.
/// Zero when both files are missing.
fn last_turn_id(path: &Path) -> u64 {
    let logged = std::fs::read(path).map(|bytes| String::from_utf8_lossy(&bytes).lines().filter_map(read_row).map(|row| row.turn_id).max().unwrap_or(0)).unwrap_or(0);
    let rated = path.parent().filter(|d| !d.as_os_str().is_empty()).map_or(0, highest_rated);
    logged.max(rated)
}

impl TurnLog {
    /// Starts the log of the next turn. A thread that has not turned yet continues from the
    /// last row already in the file.
    pub fn start(ctx: &mut TurnContext, path: &Path) -> TurnLog {
        if ctx.turn_count == 0 && !path.as_os_str().is_empty() {
            ctx.turn_count = last_turn_id(path);
        }
        ctx.turn_count += 1;
        TurnLog { turn_id: ctx.turn_count, playbook_id: String::new(), base: None, extra: Vec::new(), waiting_question: ctx.dialog.frame.open.clone() }
    }

    /// Notes what a pick of saved rules was based on (`named`, `all`, `list_shown`,
    /// `just_changed`, `asked`), so a turn that changed the wrong rules can be traced in the row.
    pub fn picked(mut self, basis: Option<&'static str>) -> TurnLog {
        self.extra.extend(basis.map(|basis| ("pick_basis".to_string(), json!(basis))));
        self
    }

    /// Writes the row. `result` is None when the turn ended early, which still keeps the router's
    /// row if the router had answered.
    pub fn finish(self, path: &Path, ts_ms: i64, utterance: &str, result: Option<&VoiceTurnResult>) {
        if path.as_os_str().is_empty() {
            return;
        }
        let mut row: Map<String, Value> = match (self.base, result) {
            (Some(Value::Object(fields)), _) => fields,
            (_, Some(res)) => {
                let path = if self.playbook_id.is_empty() { "before_router" } else { "playbook" };
                let fields = json!({ "engine": "maeve", "utterance": utterance, "outcome": res.predicted, "path": path });
                fields.as_object().cloned().unwrap_or_default()
            }
            _ => return,
        };
        row.insert("v".to_string(), json!(ROW_VERSION));
        row.insert("ts_ms".to_string(), json!(ts_ms));
        row.insert("turn_id".to_string(), json!(self.turn_id));
        row.insert("spec_version".to_string(), json!(spec_lock::compiled().spec_version));
        row.insert("playbook_id".to_string(), json!(self.playbook_id));
        row.insert("reply".to_string(), json!(result.and_then(|r| r.speech.as_deref()).unwrap_or_default()));
        row.insert("waiting_question".to_string(), json!(self.waiting_question));
        row.extend(self.extra);
        let _ = append_decision_log(path, &Value::Object(row));
    }
}
