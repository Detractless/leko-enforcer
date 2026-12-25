//! Opens a web page or shows a file in Finder with the Mac's own `open` program, and nothing else.
//! The address is built here from a checked repo name, never taken from the network, and it is
//! checked against a fixed list of hosts at the moment of opening: https only, the host exactly one
//! of the list. The address or path goes as one argument, never through a shell.

#[cfg(not(test))]
use std::process::{Command, Stdio};

#[cfg(not(test))]
const OPEN: &str = "/usr/bin/open";
/// The only hosts a page may open: Hugging Face and the companies' own pages.
const HOSTS: [&str; 5] = ["huggingface.co", "www.anthropic.com", "ai.google.dev", "openai.com", "platform.openai.com"];

#[cfg(test)]
static OPENED: std::sync::Mutex<Vec<Vec<String>>> = std::sync::Mutex::new(Vec::new());

/// What the tests find the program was asked, once each; none outside tests.
#[cfg(test)]
pub fn take_opened() -> Vec<Vec<String>> { std::mem::take(&mut *OPENED.lock().unwrap_or_else(|p| p.into_inner())) }

/// True for an https address whose host is exactly one of the allowed ones.
pub fn allowed(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    !url.chars().any(|c| c.is_control() || c.is_whitespace()) && HOSTS.contains(&host)
}

/// The Hugging Face page of `repo`, only for a plain `owner/name`.
pub fn hub_page(repo: &str) -> Option<String> {
    let plain = crate::native::settings_pages::add_model::form::local_forms::parse_repo(repo).filter(|r| r == repo)?;
    Some(format!("https://huggingface.co/{plain}"))
}

fn run(args: &[&str]) -> bool {
    #[cfg(test)]
    { OPENED.lock().unwrap_or_else(|p| p.into_inner()).push(args.iter().map(|a| a.to_string()).collect()); return true; }
    #[cfg(not(test))]
    Command::new(OPEN).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().is_ok()
}

/// Opens `url` when it is on the list; false when it is not.
pub fn open_url(url: &str) -> bool { allowed(url) && run(&[url]) }

/// Shows the file at `path` in Finder; false when there is nothing there to show.
pub fn reveal(path: &str) -> bool { path.starts_with('/') && !path.chars().any(char::is_control) && std::path::Path::new(path).exists() && run(&["-R", path]) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_https_pages_of_the_listed_hosts_open_and_a_missing_file_shows_nothing() {
        for ok in ["https://huggingface.co/a/b", "https://www.anthropic.com/", "https://openai.com/x?y=1"] { assert!(allowed(ok), "{ok}"); }
        for bad in ["http://huggingface.co/a", "https://huggingface.co.evil.com/a", "https://evil.com/huggingface.co", "https://huggingface.co@evil.com/", "https://huggingface.co:444/a",
            "file:///etc/passwd", "javascript:alert(1)", "https://huggingface.co/a b", "https://huggingface.co/a\n", "-R", ""] { assert!(!allowed(bad), "{bad}"); }
        assert_eq!(hub_page("Qwen/Qwen3-4B-GGUF").as_deref(), Some("https://huggingface.co/Qwen/Qwen3-4B-GGUF"));
        for bad in ["https://huggingface.co/a/b", "a/b/c", "../x", "a b/c", "datasets/x", ""] { assert_eq!(hub_page(bad), None, "{bad}"); }
        assert!(!open_url("https://evil.com/") && !reveal("/no/such/file.gguf") && !reveal("relative") && !reveal("-R"));
    }
}
