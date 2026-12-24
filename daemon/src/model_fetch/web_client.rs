//! The one web client: a plain name, no token, no cookie, and redirects only to allowed hosts.

use std::time::Duration;

pub const CONNECT_SECS: u64 = 15;
pub const STALL_SECS: u64 = 30;
const REAL_BASE: &str = "https://huggingface.co";

/// True for https on huggingface.co, a subdomain of it, or a subdomain of hf.co.
pub fn is_allowed_host(url: &url::Url) -> bool {
    if url.scheme() != "https" { return false; }
    match url.host_str() {
        Some(host) => host == "huggingface.co" || host.ends_with(".huggingface.co") || host.ends_with(".hf.co"),
        None => false,
    }
}

/// With a loopback base address (tests), only loopback addresses may be followed.
pub fn build(loopback: bool) -> Result<reqwest::Client, String> {
    let policy = reqwest::redirect::Policy::custom(move |attempt| {
        let ok = if loopback { super::options::is_loopback(attempt.url().as_str()) } else { is_allowed_host(attempt.url()) };
        if !ok { attempt.error("redirect to a host that is not allowed") }
        else if attempt.previous().len() > 5 { attempt.error("too many redirects") }
        else { attempt.follow() }
    });
    reqwest::Client::builder()
        .user_agent("leko-model-fetch")
        .connect_timeout(Duration::from_secs(CONNECT_SECS))
        .redirect(policy)
        .build()
        .map_err(|e| format!("cannot start the web client: {e}"))
}

/// The address of one file at one commit.
pub fn file_url(base: Option<&str>, repo: &str, revision: &str, file: &str) -> String {
    format!("{}/{repo}/resolve/{revision}/{file}", base.unwrap_or(REAL_BASE))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn allowed(text: &str) -> bool { is_allowed_host(&url::Url::parse(text).unwrap()) }

    #[test]
    fn only_hugging_face_hosts_over_https_are_allowed() {
        assert!(allowed("https://huggingface.co/a/b"));
        assert!(allowed("https://cdn-lfs.huggingface.co/x"));
        assert!(allowed("https://cas-bridge.xethub.hf.co/x"));
        assert!(!allowed("http://huggingface.co/a"));
        assert!(!allowed("https://evilhuggingface.co/a"));
        assert!(!allowed("https://huggingface.co.evil.com/a"));
        assert!(!allowed("https://example.com/a"));
    }
}
