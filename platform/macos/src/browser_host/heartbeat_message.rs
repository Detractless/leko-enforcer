//! Parse and validate one heartbeat frame and the caller origin, then record it.
//! The browser identity comes only from the host's parent process, never from the message.

use std::path::Path;

use leko_core::enforcement::browser_guard::{
    pinned_origin, write_heartbeat, HeartbeatRecord, PINNED_EXTENSION_ID, PINNED_GECKO_ID,
};
use serde_json::{json, Value};

/// The pinned extension id the caller proved, or None. Chromium passes `chrome-extension://<id>/`
/// as argv[1]; Firefox passes [manifest path, extension id].
pub fn caller_extension_id(args: &[String]) -> Option<&'static str> {
    if args.first().map(String::as_str) == Some(pinned_origin().as_str()) {
        return Some(PINNED_EXTENSION_ID);
    }
    if args.get(1).map(String::as_str) == Some(PINNED_GECKO_ID) {
        return Some(PINNED_GECKO_ID);
    }
    None
}

/// The four checked fields of a well-formed heartbeat.
#[derive(Debug, PartialEq)]
pub struct Beat {
    pub seq: u64,
    pub sent_at_ms: i64,
    pub extension_version: String,
    pub incognito_allowed: bool,
}

pub fn parse_beat(frame: &[u8]) -> Result<Beat, &'static str> {
    let value: Value = serde_json::from_slice(frame).map_err(|_| "not json")?;
    if value.get("type").and_then(Value::as_str) != Some("heartbeat") {
        return Err("not a heartbeat");
    }
    Ok(Beat {
        seq: value.get("seq").and_then(Value::as_u64).ok_or("bad seq")?,
        sent_at_ms: value.get("sent_at").and_then(Value::as_i64).ok_or("bad sent_at")?,
        extension_version: value
            .get("extension_version")
            .and_then(Value::as_str)
            .ok_or("bad extension_version")?
            .to_string(),
        incognito_allowed: value
            .get("incognito_allowed")
            .and_then(Value::as_bool)
            .ok_or("bad incognito_allowed")?,
    })
}

fn refuse(reason: &str) -> Value {
    json!({ "ok": false, "error": reason })
}

/// Handle one frame: validate the caller and message, then record the heartbeat under the
/// parent browser's bundle id. Returns the reply to send.
pub fn handle(frame: &[u8], args: &[String], parent_bundle: Option<&str>, now_ms: i64, heartbeat_dir: &Path) -> Value {
    let Some(extension_id) = caller_extension_id(args) else {
        return refuse("caller is not the Leko extension");
    };
    let beat = match parse_beat(frame) {
        Ok(beat) => beat,
        Err(reason) => return refuse(reason),
    };
    let Some(bundle_id) = parent_bundle else {
        return refuse("host was not started by a known browser");
    };
    let record = HeartbeatRecord {
        bundle_id: bundle_id.to_string(),
        extension_id: extension_id.to_string(),
        extension_version: beat.extension_version,
        incognito_allowed: beat.incognito_allowed,
        seq: beat.seq,
        sent_at_ms: beat.sent_at_ms,
        received_at_ms: now_ms,
    };
    match write_heartbeat(heartbeat_dir, &record) {
        Ok(_) => json!({ "ok": true, "seq": beat.seq }),
        Err(_) => refuse("could not record the heartbeat"),
    }
}
