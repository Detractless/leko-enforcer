//! Reads the words of `leko-model-ask` and its options. Four options exist: a folder for the
//! list, and three that only tests need (a loopback address, a stand-in for the Keychain program
//! and a shorter time limit). A test option never reaches the real services: the address must be
//! loopback and needs the Keychain stand-in, so the real Keychain is never read for it.

use std::path::PathBuf;
use std::time::Duration;

use crate::model_keys::key_store::KeyStore;
use crate::model_services::service_call::TOTAL;

pub const USAGE: &str = "usage: leko-model-ask add | ask <id> | remove <id> [--support-dir DIR] [--base-url http://127.0.0.1:PORT] [--key-tool PATH] [--timeout-ms N]";

#[derive(Debug, PartialEq, Eq)]
pub enum Word {
    Add,
    Ask(String),
    Remove(String),
}

#[derive(Debug)]
pub struct Options {
    pub word: Word,
    pub support_dir: PathBuf,
    /// Only a loopback address is accepted; none means the real services.
    pub base_url: Option<String>,
    pub key_tool: Option<PathBuf>,
    pub total: Duration,
}

/// True for `http://` followed by 127.0.0.1, localhost or [::1].
pub fn is_loopback(base: &str) -> bool {
    match url::Url::parse(base) {
        Ok(u) => u.scheme() == "http" && matches!(u.host_str(), Some("127.0.0.1" | "localhost" | "[::1]" | "::1")),
        Err(_) => false,
    }
}

impl Options {
    /// The real Keychain, or the stand-in a test gave.
    pub fn key_store(&self) -> KeyStore {
        self.key_tool.clone().map(KeyStore::with_tool).unwrap_or_else(KeyStore::real)
    }
}

pub fn parse(args: &[String]) -> Result<Options, String> {
    let mut words: Vec<&String> = Vec::new();
    let (mut dir, mut base, mut tool, mut ms) = (None, None, None, None);
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--support-dir" | "--base-url" | "--key-tool" | "--timeout-ms" => {
                let value = it.next().ok_or_else(|| format!("{arg} needs a value"))?;
                match arg.as_str() {
                    "--support-dir" => dir = Some(PathBuf::from(value)),
                    "--base-url" => base = Some(value.trim_end_matches('/').to_string()),
                    "--key-tool" => tool = Some(PathBuf::from(value)),
                    _ => ms = Some(value.parse::<u64>().map_err(|_| "--timeout-ms needs a whole number".to_string())?),
                }
            }
            flag if flag.starts_with('-') => return Err(format!("unknown option {flag}")),
            _ => words.push(arg),
        }
    }
    let word = match words.as_slice() {
        [w] if w.as_str() == "add" => Word::Add,
        [w, id] if w.as_str() == "ask" => Word::Ask((*id).clone()),
        [w, id] if w.as_str() == "remove" => Word::Remove((*id).clone()),
        _ => return Err("a word is needed: add, ask <id> or remove <id>".to_string()),
    };
    if let Some(b) = &base {
        if !is_loopback(b) { return Err("--base-url must be a loopback address".to_string()); }
        // A real key must never go to a test address.
        if tool.is_none() { return Err("--base-url needs a --key-tool".to_string()); }
    }
    if tool.is_some() && base.is_none() && dir.is_none() { return Err("--key-tool needs a loopback --base-url or a --support-dir".to_string()); }
    if ms.is_some() && base.is_none() { return Err("--timeout-ms needs a loopback --base-url".to_string()); }
    let total = ms.map(Duration::from_millis).unwrap_or(TOTAL);
    Ok(Options { word, support_dir: dir.unwrap_or_else(leko_core::store::default_pill_config_dir), base_url: base, key_tool: tool, total })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> { list.iter().map(|s| s.to_string()).collect() }

    #[test]
    fn only_loopback_addresses_and_known_words_are_taken() {
        assert!(parse(&args(&["add", "--base-url", "http://127.0.0.1:8080", "--key-tool", "/bin/sh"])).is_ok());
        assert!(parse(&args(&["add", "--base-url", "http://127.0.0.1:8080"])).is_err(), "the real Keychain never goes with a test address");
        assert_eq!(parse(&args(&["ask", "own-x"])).unwrap().word, Word::Ask("own-x".to_string()));
        assert!(parse(&args(&["add", "--base-url", "https://api.openai.com/v1"])).is_err());
        assert!(parse(&args(&["add", "--key-tool", "/bin/sh"])).is_err());
        assert!(parse(&args(&["add", "--key-tool", "/bin/sh", "--support-dir", "/tmp/x"])).is_ok());
        assert!(parse(&args(&["add", "--timeout-ms", "5"])).is_err());
        for bad in [&[][..], &["ask"], &["add", "x"], &["frob"], &["add", "--bogus"], &["remove", "a", "b"], &["add", "--support-dir"]] {
            assert!(parse(&args(bad)).is_err(), "{bad:?}");
        }
    }
}
