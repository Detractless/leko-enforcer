//! `ask` for a local model: one chat request to the runner on this Mac with its password. No
//! redirect is followed, the reply is cut off at a size cap, and the whole call, including the wait
//! for a runner that is still loading, stays within the total limit (20 seconds). A runner that was
//! only just asked for has no record yet, so a missing one is waited for up to 5 seconds; then there
//! is one error line.
//!
//! The voice service sends one JSON object with `messages` and `tools`; it is passed on with room to
//! think, and the calls that come back are written as the `say` and `tools` object the service reads
//! from every model. Any other text is sent as one plain message.

use std::time::{Duration, Instant};

use serde_json::{json, Map, Value};

use super::runner_record;
use crate::fail::Fail;
use crate::options::Options;

const REPLY_CAP: usize = 1024 * 1024;
const REPLY_TOKENS: u32 = 700;
/// How long a runner that is not there yet is waited for.
const START_WAIT: Duration = Duration::from_secs(5);
const ROUND: Duration = Duration::from_millis(250);
/// The longest answer to a request with tools, the thinking included.
const TOOL_REPLY_TOKENS: u32 = 1600;

/// The request to the runner for what came on the input.
fn body_for(prompt: &str) -> Value {
    let own = serde_json::from_str::<Value>(prompt).ok().filter(|v| v["messages"].is_array() && v["tools"].is_array());
    match own {
        Some(own) => json!({
            "model": "local",
            "messages": own["messages"],
            "tools": own["tools"],
            "max_tokens": TOOL_REPLY_TOKENS,
            "stream": false,
            "temperature": 0.6,
            "top_p": 0.95,
            "chat_template_kwargs": { "enable_thinking": true },
        }),
        None => json!({
            "model": "local",
            "messages": [{ "role": "user", "content": prompt }],
            "max_tokens": REPLY_TOKENS,
            "stream": false,
            "chat_template_kwargs": { "enable_thinking": false },
        }),
    }
}

/// One call as `{"tool": name, ...}`. A small model often writes every key and leaves the ones it
/// does not mean empty, `always` false or `minutes` 0; those count as not given.
fn call_of(call: &Value) -> Option<Value> {
    let given: Map<String, Value> = match call.pointer("/function/arguments")? {
        Value::String(text) if text.trim().is_empty() => Map::new(),
        Value::String(text) => serde_json::from_str(text).ok()?,
        Value::Object(keys) => keys.clone(),
        _ => return None,
    };
    // Hours that are written out say more than an `always` beside them.
    let hours = ["start", "end"].iter().all(|key| given.get(*key).and_then(Value::as_str).is_some_and(|text| !text.is_empty()));
    let unset = |key: &str, v: &Value| (key == "always" && (hours || *v == json!(false))) || (key == "minutes" && *v == json!(0));
    let empty = |key: &str, v: &Value| v.is_null() || *v == json!("") || *v == json!([]) || unset(key, v);
    let mut keys: Map<String, Value> = given.into_iter().filter(|(key, v)| !empty(key, v)).collect();
    keys.insert("tool".to_string(), json!(call.pointer("/function/name")?.as_str()?));
    Some(Value::Object(keys))
}

/// The answer text: plain words as they are, or `{"say", "tools"}` when the model called tools. None
/// for nothing at all and for a call the runner could not read, which would show up as odd marks.
fn answer_of(message: &Value) -> Option<String> {
    let say = message["content"].as_str().unwrap_or("").trim();
    if say.contains("<tool_call") || say.contains("<function=") { return None; }
    match message["tool_calls"].as_array().filter(|calls| !calls.is_empty()) {
        Some(calls) => {
            let tools = calls.iter().map(call_of).collect::<Option<Vec<_>>>()?;
            Some(json!({ "say": say, "tools": tools }).to_string())
        }
        None => (!say.is_empty()).then(|| say.to_string()),
    }
}

pub async fn run(opts: &Options, id: &str, prompt: &str) -> Result<String, Fail> {
    let began = Instant::now();
    let deadline = began + opts.local.total;
    let start_by = began + START_WAIT.min(opts.local.total);
    let http = reqwest::Client::builder()
        .user_agent("leko-model-ask")
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .build()
        .map_err(|_| Fail::new("service_error", "the web client could not start"))?;
    let body = body_for(prompt);
    // Once more, for a request with tools only.
    let mut again = body["tools"].is_array();
    loop {
        // Read again each round: a runner that is being started or changed writes a new record.
        let Some(rec) = runner_record::read(&opts.support_dir).filter(|r| r.id == id && runner_record::is_alive(r.runner_pid)) else {
            if Instant::now() >= start_by { return Err(Fail::new("not_running", "the local model is not running")); }
            tokio::time::sleep(ROUND.min(start_by.saturating_duration_since(Instant::now()))).await;
            continue;
        };
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() { return Err(Fail::new("slow", "the local model did not answer in time")); }
        let url = format!("http://127.0.0.1:{}/v1/chat/completions", rec.port);
        let sent = http.post(&url).bearer_auth(&rec.password).json(&body).timeout(left).send().await;
        match sent {
            // Not listening yet, or still loading the model: wait a little and try again.
            Err(e) if e.is_connect() => {}
            Err(e) if e.is_timeout() => return Err(Fail::new("slow", "the local model did not answer in time")),
            Err(_) => return Err(Fail::new("offline", "the local model could not be reached")),
            Ok(mut resp) => {
                let status = resp.status();
                if status.is_redirection() { return Err(Fail::new("redirect", "the runner sent the request somewhere else; it was not followed")); }
                if status.as_u16() != 503 {
                    let mut bytes = Vec::new();
                    while let Some(chunk) = resp.chunk().await.map_err(|_| Fail::new("offline", "the local model could not be reached"))? {
                        bytes.extend_from_slice(&chunk);
                        if bytes.len() > REPLY_CAP { return Err(Fail::new("too_big", "the local model reply is too long")); }
                    }
                    if !status.is_success() { return Err(Fail::new("service_error", "the local model answered with an error")); }
                    let v: Value = serde_json::from_slice(&bytes).map_err(|_| Fail::new("bad_answer", "the local model gave an answer that cannot be used"))?;
                    match v.pointer("/choices/0/message").and_then(answer_of) {
                        Some(answer) => return Ok(answer),
                        // It thought and then said nothing: asked again, most answers come.
                        None if again => {
                            again = false;
                            continue;
                        }
                        None => return Err(Fail::new("empty", "the local model gave no answer")),
                    }
                }
            }
        }
        tokio::time::sleep(ROUND.min(deadline.saturating_duration_since(Instant::now()))).await;
    }
}
