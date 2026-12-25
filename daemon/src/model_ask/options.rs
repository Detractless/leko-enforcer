//! Reads the words of `leko-model-ask` and its options. One option is for the app: a
//! folder for the list. The others only tests need: a loopback address, a stand-in for the Keychain
//! program, a shorter time limit and the seams of the local words (`LocalSeams`). A test option never
//! reaches the real services: an address must be loopback, and the service one needs the Keychain
//! stand-in, so the real Keychain is never read for it.

use std::path::PathBuf;
use std::time::Duration;

use crate::model_keys::key_store::KeyStore;
use crate::model_services::service_call::TOTAL;

pub const USAGE: &str = "usage: leko-model-ask add | ask <id> | remove <id> | serve <id> | look <name> | search [words] | about <owner/model> | sweep [--support-dir DIR] [--base-url http://127.0.0.1:PORT] [--key-tool PATH] [--timeout-ms N]";

#[derive(Debug, PartialEq, Eq)]
pub enum Word {
    Add,
    Ask(String),
    Remove(String),
    /// Runs a local model's runner until the input closes.
    Serve(String),
    /// Reads a Hugging Face name and shows the file it would use; saves nothing.
    Look(String),
    /// Lists models on Hugging Face: the popular ones that fit this Mac, or what the words find.
    Search(Option<String>),
    /// Reads one model's facts and description for its page; saves nothing.
    About(String),
    /// Ends a runner left over from an earlier run.
    Sweep,
}

/// Test seams of the local words. They are only accepted together with `--support-dir`.
#[derive(Debug)]
pub struct LocalSeams {
    pub llama_server: Option<PathBuf>,
    pub hub_url: Option<String>,
    pub memory_bytes: Option<u64>,
    pub free_bytes: Option<u64>,
    /// The longest a local model may take, 20 s unless a test shortens it.
    pub total: Duration,
}

pub const LOCAL_TOTAL: Duration = Duration::from_secs(20);

impl Default for LocalSeams {
    fn default() -> Self { LocalSeams { llama_server: None, hub_url: None, memory_bytes: None, free_bytes: None, total: LOCAL_TOTAL } }
}

#[derive(Debug)]
pub struct Options {
    pub word: Word,
    pub support_dir: PathBuf,
    /// Only a loopback address is accepted; none means the real services.
    pub base_url: Option<String>,
    pub key_tool: Option<PathBuf>,
    pub total: Duration,
    pub local: LocalSeams,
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
    let mut local = LocalSeams::default();
    let mut seam_used = false;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--support-dir" | "--base-url" | "--key-tool" | "--timeout-ms" | "--llama-server" | "--hub-url" | "--memory-bytes" | "--free-bytes" => {
                let value = it.next().ok_or_else(|| format!("{arg} needs a value"))?;
                let whole = |name: &str| value.parse::<u64>().map_err(|_| format!("{name} needs a whole number"));
                match arg.as_str() {
                    "--support-dir" => dir = Some(PathBuf::from(value)),
                    "--base-url" => base = Some(value.trim_end_matches('/').to_string()),
                    "--key-tool" => tool = Some(PathBuf::from(value)),
                    "--timeout-ms" => ms = Some(whole("--timeout-ms")?),
                    "--llama-server" => { seam_used = true; local.llama_server = Some(PathBuf::from(value)) }
                    "--hub-url" => { seam_used = true; local.hub_url = Some(value.trim_end_matches('/').to_string()) }
                    "--memory-bytes" => { seam_used = true; local.memory_bytes = Some(whole("--memory-bytes")?) }
                    _ => { seam_used = true; local.free_bytes = Some(whole("--free-bytes")?) }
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
        [w, id] if w.as_str() == "serve" => Word::Serve((*id).clone()),
        [w, name] if w.as_str() == "look" => Word::Look((*name).clone()),
        [w] if w.as_str() == "search" => Word::Search(None),
        [w, text] if w.as_str() == "search" => Word::Search(Some((*text).clone())),
        [w, name] if w.as_str() == "about" => Word::About((*name).clone()),
        [w] if w.as_str() == "sweep" => Word::Sweep,
        _ => return Err("a word is needed: add, ask <id>, remove <id>, serve <id>, look <name>, search [words], about <owner/model> or sweep".to_string()),
    };
    if seam_used && dir.is_none() { return Err("--llama-server, --hub-url, --memory-bytes and --free-bytes need a --support-dir".to_string()); }
    if let Some(h) = &local.hub_url { if !is_loopback(h) { return Err("--hub-url must be a loopback address".to_string()); } }
    if let Some(b) = &base {
        if !is_loopback(b) { return Err("--base-url must be a loopback address".to_string()); }
        // A real key must never go to a test address.
        if tool.is_none() { return Err("--base-url needs a --key-tool".to_string()); }
    }
    if tool.is_some() && base.is_none() && dir.is_none() { return Err("--key-tool needs a loopback --base-url or a --support-dir".to_string()); }
    if ms.is_some() && base.is_none() && dir.is_none() { return Err("--timeout-ms needs a loopback --base-url or a --support-dir".to_string()); }
    let total = ms.map(Duration::from_millis).unwrap_or(TOTAL);
    if let Some(m) = ms { local.total = Duration::from_millis(m); }
    Ok(Options { word, support_dir: dir.unwrap_or_else(leko_core::store::default_pill_config_dir), base_url: base, key_tool: tool, total, local })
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
