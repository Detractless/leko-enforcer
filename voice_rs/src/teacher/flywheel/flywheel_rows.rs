//! One stamped training row per graded item: a route goes to `flywheel_router.jsonl` (sentence to
//! label) and an answer or an abstain goes to `flywheel_talking.jsonl` (sentence to reply). Each
//! row carries its version, the time, the spec version and part hashes, and the backend and model.

use std::path::Path;

use leko_core::spec_lock;
use serde_json::{json, Value};

use super::queue_file::append;
use crate::teacher::reply_json::Reply;

pub const ROW_VERSION: u64 = 1;
pub const ROUTER_FILE: &str = "flywheel_router.jsonl";
pub const TALKING_FILE: &str = "flywheel_talking.jsonl";

pub struct Graded<'a> {
    pub entry_id: &'a str,
    pub sentence: &'a str,
    pub reply: &'a Reply,
    pub backend: &'a str,
    pub model: &'a str,
    pub ts_ms: i64,
}

fn stamp(graded: &Graded) -> serde_json::Map<String, Value> {
    let policy = spec_lock::compiled();
    let fields = json!({
        "v": ROW_VERSION,
        "ts_ms": graded.ts_ms,
        "entry_id": graded.entry_id,
        "sentence": graded.sentence,
        "spec_version": policy.spec_version,
        "hashes": policy.hashes,
        "backend": graded.backend,
        "model": graded.model,
    });
    fields.as_object().cloned().unwrap_or_default()
}

/// Adds the row for one graded item to the file its kind belongs to.
pub fn write(dir: &Path, graded: &Graded) -> Result<(), String> {
    let mut row = stamp(graded);
    let file = match graded.reply {
        Reply::Route { label, sub_label, sentence, confidence } => {
            row.insert("label".to_string(), json!(label));
            row.insert("sub_label".to_string(), json!(sub_label));
            row.insert("understood".to_string(), json!(sentence));
            row.insert("confidence".to_string(), json!(confidence));
            ROUTER_FILE
        }
        Reply::Answer { text, confidence } => {
            row.insert("reply".to_string(), json!(text));
            row.insert("confidence".to_string(), json!(confidence));
            TALKING_FILE
        }
        Reply::Abstain => {
            row.insert("reply".to_string(), Value::Null);
            TALKING_FILE
        }
        Reply::Skip { reason } => {
            row.insert("reply".to_string(), Value::Null);
            row.insert("skip".to_string(), json!(reason));
            TALKING_FILE
        }
    };
    append(&dir.join(file), &Value::Object(row))
}
