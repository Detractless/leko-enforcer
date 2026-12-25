//! One plain GET to Hugging Face (or the loopback stand-in a test gave). The limits are fixed:
//! 10 s to connect, 15 s in all, 8 MiB of answer and no redirect followed. The client sends a
//! generic name and nothing about the user. Every failure has its own code and one plain line.

use std::time::Duration;

use serde_json::Value;

use crate::fail::Fail;
use crate::options::Options;

const ANSWER_CAP: usize = 8 * 1024 * 1024;
pub const HUB: &str = "https://huggingface.co";
/// The longest one word may take, whatever the test options say.
pub const LONGEST: Duration = Duration::from_secs(15);

pub struct Hub {
    http: reqwest::Client,
    base: String,
}

fn offline(e: reqwest::Error) -> Fail {
    if e.is_timeout() { Fail::new("slow", "Hugging Face did not answer in time") } else { Fail::new("offline", "no connection") }
}

/// The time limit of one word: 15 s, or less when a test shortens it.
pub fn limit(opts: &Options) -> Duration { opts.local.total.min(LONGEST) }

impl Hub {
    pub fn new(opts: &Options) -> Result<Hub, Fail> {
        let http = reqwest::Client::builder()
            .user_agent("leko-model-ask")
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(10))
            .timeout(limit(opts))
            .build()
            .map_err(|_| Fail::new("service_error", "the web client could not start"))?;
        Ok(Hub { http, base: opts.local.hub_url.clone().unwrap_or_else(|| HUB.to_string()) })
    }

    /// The body of `path` (starting with a slash), at most 8 MiB.
    pub async fn get(&self, path: &str) -> Result<Vec<u8>, Fail> {
        let mut resp = self.http.get(format!("{}{path}", self.base)).send().await.map_err(offline)?;
        let status = resp.status();
        if status.is_redirection() { return Err(Fail::new("redirect", "Hugging Face sent the request somewhere else; it was not followed")); }
        match status.as_u16() {
            200 => {}
            401 | 403 => return Err(Fail::new("gated", "that model needs a login on Hugging Face, so it cannot be added here")),
            404 => return Err(Fail::new("not_found", "Hugging Face has no model with that name")),
            _ => return Err(Fail::new("service_error", "Hugging Face answered with an error")),
        }
        let mut body = Vec::new();
        while let Some(chunk) = resp.chunk().await.map_err(offline)? {
            body.extend_from_slice(&chunk);
            if body.len() > ANSWER_CAP { return Err(Fail::new("bad_answer", "the Hugging Face answer is too long")); }
        }
        Ok(body)
    }

    pub async fn json(&self, path: &str) -> Result<Value, Fail> {
        let body = self.get(path).await?;
        serde_json::from_slice(&body).map_err(|_| Fail::new("bad_answer", "Hugging Face gave an answer that cannot be used"))
    }
}
