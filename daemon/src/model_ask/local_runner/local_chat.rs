//! `ask` for a local model: one chat request to the runner on this Mac with its password. No
//! redirect is followed, the reply is cut off at a size cap, and the whole call, including the wait
//! for a runner that is still loading, stays within the total limit (20 seconds). A runner that was
//! only just asked for has no record yet, so a missing one is waited for up to 5 seconds; then there
//! is one error line.

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::runner_record;
use crate::fail::Fail;
use crate::options::Options;

const REPLY_CAP: usize = 1024 * 1024;
const REPLY_TOKENS: u32 = 700;
/// How long a runner that is not there yet is waited for.
const START_WAIT: Duration = Duration::from_secs(5);
const ROUND: Duration = Duration::from_millis(250);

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
    let body = json!({
        "model": "local",
        "messages": [{ "role": "user", "content": prompt }],
        "max_tokens": REPLY_TOKENS,
        "stream": false,
        "chat_template_kwargs": { "enable_thinking": false },
    });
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
                    let text = v.pointer("/choices/0/message/content").and_then(Value::as_str).unwrap_or("").trim().to_string();
                    if text.is_empty() { return Err(Fail::new("empty", "the local model gave no answer")); }
                    return Ok(text);
                }
            }
        }
        tokio::time::sleep(ROUND.min(deadline.saturating_duration_since(Instant::now()))).await;
    }
}
