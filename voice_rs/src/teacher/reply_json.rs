//! Reading what the CLI printed. The text is taken from the output shape the settings name (a
//! field of one JSON object, the last message file, or the result event of a stream), then it must
//! be exactly one agreed JSON object: an answer, a route or an abstain, with exactly its keys and
//! types. Anything else is a named reason, never spoken.

use serde_json::{Map, Value};

use super::settings::{OutputKind, Settings};

#[derive(Clone, Debug, PartialEq)]
pub enum Reply {
    Answer { text: String, confidence: f64 },
    Route { label: String, sub_label: String, sentence: String, confidence: f64 },
    Abstain,
    /// The grader's verdict that the turn is no phrase to learn (a UI bug, a state bug, a wording note).
    Skip { reason: String },
}

/// The reason `parse` gives for a `kind` it does not know; the grader treats it as a skip.
pub const UNKNOWN_KIND: &str = "kind is not answer, route, abstain or skip";

/// The model's text out of the raw output.
pub fn model_text(settings: &Settings, stdout: &str, file: Option<&str>) -> Result<String, String> {
    match settings.output {
        OutputKind::LastFile => file.map(|t| t.to_string()).ok_or_else(|| "no last message file".to_string()),
        OutputKind::JsonField => {
            let value: Value = serde_json::from_str(stdout.trim()).map_err(|_| "output is not json".to_string())?;
            field_text(&value, &settings.output_key)
        }
        OutputKind::StreamResult => {
            let event = stdout
                .lines()
                .filter_map(|line| serde_json::from_str::<Value>(line.trim()).ok())
                .filter(|v| ["event", "type"].iter().any(|k| v.get(*k).and_then(Value::as_str) == Some(settings.output_event.as_str())))
                .last()
                .ok_or_else(|| "no result event".to_string())?;
            // Some tools put the text on the event itself, others one level down under the event's name.
            let inner = event.get(settings.output_event.as_str()).filter(|v| v.is_object());
            field_text(&event, &settings.output_key).or_else(|e| inner.map_or(Err(e), |v| field_text(v, &settings.output_key)))
        }
    }
}

fn field_text(value: &Value, key: &str) -> Result<String, String> {
    value.get(key).and_then(Value::as_str).map(str::to_string).ok_or_else(|| format!("no text in field {key}"))
}

/// The whole read: exit code, shape, then the strict reply. The error is the reason for the queue.
pub fn read(settings: &Settings, code: Option<i32>, stdout: &str, file: Option<&str>) -> Result<Reply, String> {
    if code != Some(0) {
        return Err(format!("exit code {}", code.map_or("none".to_string(), |c| c.to_string())));
    }
    let text = model_text(settings, stdout, file)?;
    if text.trim().is_empty() {
        return Err("empty output".to_string());
    }
    parse(&text)
}

fn text_key(map: &Map<String, Value>, key: &str) -> Result<String, String> {
    map.get(key).and_then(Value::as_str).map(str::to_string).ok_or_else(|| format!("{key} must be text"))
}

fn confidence(map: &Map<String, Value>) -> Result<f64, String> {
    match map.get("confidence").and_then(Value::as_f64) {
        Some(c) if (0.0..=1.0).contains(&c) => Ok(c),
        _ => Err("confidence must be a number from 0 to 1".to_string()),
    }
}

fn exact_keys(map: &Map<String, Value>, keys: &[&str]) -> Result<(), String> {
    if map.len() == keys.len() && keys.iter().all(|k| map.contains_key(*k)) {
        Ok(())
    } else {
        Err("the keys are not the agreed ones".to_string())
    }
}

/// One agreed JSON object and nothing around it.
pub fn parse(text: &str) -> Result<Reply, String> {
    let text = text.trim();
    if !text.starts_with('{') || !text.ends_with('}') {
        return Err("not a bare json object".to_string());
    }
    let Value::Object(map) = serde_json::from_str::<Value>(text).map_err(|_| "not json".to_string())? else {
        return Err("not a json object".to_string());
    };
    match map.get("kind").and_then(Value::as_str) {
        Some("answer") => {
            exact_keys(&map, &["kind", "text", "confidence"])?;
            Ok(Reply::Answer { text: text_key(&map, "text")?, confidence: confidence(&map)? })
        }
        Some("route") => {
            exact_keys(&map, &["kind", "label", "sub_label", "sentence", "confidence"])?;
            Ok(Reply::Route {
                label: text_key(&map, "label")?,
                sub_label: text_key(&map, "sub_label")?,
                sentence: text_key(&map, "sentence")?,
                confidence: confidence(&map)?,
            })
        }
        Some("abstain") => exact_keys(&map, &["kind"]).map(|_| Reply::Abstain),
        Some("skip") => {
            exact_keys(&map, &["kind", "reason"])?;
            Ok(Reply::Skip { reason: text_key(&map, "reason")? })
        }
        _ => Err(UNKNOWN_KIND.to_string()),
    }
}
