//! The only code that sends a key over the web. The key goes in one header of each request and
//! nowhere else. No redirect is ever followed (a redirect answer is a failure), every request
//! shares one total time limit, a reply is cut off at a size cap, and no text from a service is
//! echoed: every failure line is fixed text.

use std::time::{Duration, Instant};

use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION};
use serde_json::json;

use super::model_names;
use super::service_table::{Shape, Target};
use crate::fail::Fail;

/// All requests of one run together stay under this; the caller allows 8 seconds.
pub const TOTAL: Duration = Duration::from_secs(7);
const LIST_CAP: usize = 8 * 1024 * 1024;
const CHAT_CAP: usize = 1024 * 1024;
const REPLY_TOKENS: u32 = 3000;
const MAX_PAGES: usize = 5;

pub struct Client {
    http: reqwest::Client,
    target: Target,
    deadline: Instant,
}

fn status_fail(status: u16) -> Fail {
    match status {
        401 | 403 => Fail::new("key_refused", "the service refused the key"),
        404 => Fail::new("no_model", "the service does not know that model"),
        429 => Fail::new("limit", "the service says the limit or the credit is used up"),
        _ => Fail::new("service_error", "the service answered with an error"),
    }
}

impl Client {
    pub fn new(target: Target, key: &str, total: Duration) -> Result<Client, Fail> {
        let bad = || Fail::new("bad_key", "that key cannot be sent");
        let mut headers = HeaderMap::new();
        let mut put = |name: reqwest::header::HeaderName, value: String| -> Result<(), Fail> {
            let mut v = HeaderValue::from_str(&value).map_err(|_| bad())?;
            v.set_sensitive(true);
            headers.insert(name, v);
            Ok(())
        };
        match target.shape {
            Shape::OpenAi => put(AUTHORIZATION, format!("Bearer {key}"))?,
            Shape::Anthropic => {
                put(reqwest::header::HeaderName::from_static("x-api-key"), key.to_string())?;
                put(reqwest::header::HeaderName::from_static("anthropic-version"), "2023-06-01".to_string())?;
            }
        }
        let http = reqwest::Client::builder()
            .user_agent("leko-model-ask")
            .default_headers(headers)
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(total)
            .build()
            .map_err(|_| Fail::new("service_error", "the web client could not start"))?;
        Ok(Client { http, target, deadline: Instant::now() + total })
    }

    async fn send(&self, req: reqwest::RequestBuilder, cap: usize) -> Result<(u16, Vec<u8>), Fail> {
        let left = self.deadline.saturating_duration_since(Instant::now());
        let slow = || Fail::new("slow", "the service did not answer in time");
        if left.is_zero() { return Err(slow()); }
        let offline = |e: reqwest::Error| if e.is_timeout() { slow() } else { Fail::new("offline", "no connection") };
        let mut resp = req.timeout(left).send().await.map_err(offline)?;
        let status = resp.status();
        if status.is_redirection() { return Err(Fail::new("redirect", "the service sent the request somewhere else; it was not followed")); }
        let mut body = Vec::new();
        while let Some(chunk) = resp.chunk().await.map_err(offline)? {
            body.extend_from_slice(&chunk);
            if body.len() > cap { return Err(Fail::new("too_big", "the service reply is too long")); }
        }
        Ok((status.as_u16(), body))
    }

    async fn get(&self, path: &str, cap: usize) -> Result<Vec<u8>, Fail> {
        let (status, body) = self.send(self.http.get(format!("{}{path}", self.target.base)), cap).await?;
        // Google answers a wrong key with 400 on the list.
        let refused = status == 400 && self.target.service == "google";
        if refused { return Err(status_fail(401)); }
        if !(200..300).contains(&status) { return Err(status_fail(status)); }
        Ok(body)
    }

    /// Every model name the key can see. A service whose list is public is first asked a cheap
    /// question that refuses a bad key.
    pub async fn list_names(&self) -> Result<Vec<String>, Fail> {
        let unreadable = || Fail::new("list_broken", "the service model list could not be read");
        if let Some(path) = self.target.key_check { self.get(path, CHAT_CAP).await?; }
        match self.target.shape {
            Shape::OpenAi => model_names::openai_names(&self.get("/models", LIST_CAP).await?).ok_or_else(unreadable),
            Shape::Anthropic => {
                let (mut all, mut after) = (Vec::new(), None::<String>);
                for _ in 0..MAX_PAGES {
                    let path = match &after {
                        Some(id) => format!("/models?limit=1000&after_id={}", url::form_urlencoded::byte_serialize(id.as_bytes()).collect::<String>()),
                        None => "/models?limit=1000".to_string(),
                    };
                    let (names, next) = model_names::anthropic_page(&self.get(&path, LIST_CAP).await?).ok_or_else(unreadable)?;
                    all.extend(names);
                    match next {
                        Some(id) => after = Some(id),
                        None => break,
                    }
                }
                Ok(all)
            }
        }
    }

    /// True when the service knows the name although its list does not show it (an alias).
    pub async fn knows_by_lookup(&self, model: &str) -> bool {
        let plain = model.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | ':' | '-'));
        if !self.target.lookup_one || !plain { return false; }
        self.get(&format!("/models/{model}"), CHAT_CAP).await.is_ok()
    }

    /// One message in, the answer text out.
    pub async fn chat(&self, model: &str, prompt: &str) -> Result<String, Fail> {
        let (path, answer): (&str, fn(&[u8]) -> Option<String>) = match self.target.shape {
            Shape::OpenAi => ("/chat/completions", model_names::openai_answer),
            Shape::Anthropic => ("/messages", model_names::anthropic_answer),
        };
        let mut body = json!({ "model": model, "messages": [{ "role": "user", "content": prompt }] });
        body[self.target.limit_field] = json!(REPLY_TOKENS);
        let req = self.http.post(format!("{}{path}", self.target.base)).json(&body);
        let (status, reply) = self.send(req, CHAT_CAP).await?;
        if !(200..300).contains(&status) { return Err(status_fail(status)); }
        match answer(&reply) {
            Some(text) if !text.is_empty() => Ok(text),
            _ => Err(Fail::new("empty", "the service sent no answer text")),
        }
    }
}
