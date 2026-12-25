//! The one command line of the runner. It listens on this Mac only, the password is in the
//! environment and never on the command line, the web page and the extra web addresses are off,
//! and the model leaves memory after a quiet time. The context is 8192 tokens: the request with its
//! tools is under 3000 tokens and an answer is cut off at 1600, so 8192 leaves room. A model that
//! can think may do so for at most 250 tokens: at about 43 a second on an M4 that is 6 seconds, which
//! keeps an answer with the start of the model well inside the 20 second limit.

use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};

pub const CONTEXT: &str = "8192";
pub const QUIET_SECONDS: &str = "300";
pub const THINKING_TOKENS: &str = "250";

/// The arguments, in order. Nothing here is secret.
pub fn args(model: &Path, port: u16) -> Vec<String> {
    let port = port.to_string();
    let mut list: Vec<String> = ["--host", "127.0.0.1", "--port", &port, "--no-ui", "--offline", "--sleep-idle-seconds", QUIET_SECONDS, "-np", "1", "-c", CONTEXT, "--no-slots", "--cors-origins", "localhost", "--cache-ram", "0", "--jinja", "--reasoning-budget", THINKING_TOKENS, "-m"]
        .iter().map(|s| s.to_string()).collect();
    list.push(model.display().to_string());
    list
}

/// Starts the runner in its own process group with only the three variables it needs. Its
/// own output is dropped.
pub fn start(program: &Path, model: &Path, port: u16, password: &str) -> std::io::Result<Child> {
    let home = std::env::var("HOME").unwrap_or_default();
    let path = std::env::var("PATH").unwrap_or_else(|_| "/usr/bin:/bin".to_string());
    Command::new(program)
        .args(args(model, port))
        .env_clear()
        .env("LLAMA_API_KEY", password)
        .env("HOME", home)
        .env("PATH", path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_line_is_loopback_only_and_has_no_password_or_extra_pages() {
        let list = args(Path::new("/m/a.gguf"), 5555);
        let has = |a: &str| list.iter().any(|x| x == a);
        assert!(has("--no-ui") && has("--offline") && has("--no-slots") && has("--sleep-idle-seconds"));
        assert_eq!(list[list.iter().position(|x| x == "--host").unwrap() + 1], "127.0.0.1");
        assert_eq!(list.last().unwrap(), "/m/a.gguf");
        for banned in ["--api-key", "--props", "--metrics", "--tools", "--agent", "0.0.0.0"] { assert!(!has(banned), "{banned}"); }
    }
}
