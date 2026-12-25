//! The Keychain, reached through Apple's own `security` program. A key goes in on the program's
//! standard input (`security -i`), so it is in no argument list and no environment value; it
//! comes out on standard output. The program runs with an empty environment but HOME and USER and
//! is stopped after a few seconds, because a locked Keychain may wait for an answer from a person.
//! Nothing this file prints or returns holds the key except `read`.

use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The Keychain service name of every key; the account is the model's id.
pub const SERVICE: &str = "com.leko.model-key";
const REAL_TOOL: &str = "/usr/bin/security";
/// What `security` ends with when the item is not there.
const NOT_FOUND: i32 = 44;
const LIMIT: Duration = Duration::from_secs(6);

pub struct KeyStore {
    program: PathBuf,
}

impl KeyStore {
    pub fn real() -> KeyStore { KeyStore { program: PathBuf::from(REAL_TOOL) } }

    /// A stand-in program for tests; the options file only allows it beside a test address.
    pub fn with_tool(program: PathBuf) -> KeyStore { KeyStore { program } }

    /// Saves the key and reads it back, because `security -i` can end well after a refusal.
    pub fn save(&self, id: &str, key: &str) -> Result<(), String> {
        let line = format!("add-generic-password -U -a {id} -s {SERVICE} -w \"{key}\"\n");
        self.run(&["-i"], Some(&line))?;
        match self.read(id)? {
            Some(back) if back == key => Ok(()),
            _ => Err("the Keychain did not keep the key".to_string()),
        }
    }

    /// `None` when there is no key for the id.
    pub fn read(&self, id: &str) -> Result<Option<String>, String> {
        let (code, out) = self.run(&["find-generic-password", "-a", id, "-s", SERVICE, "-w"], None)?;
        match code {
            0 => Ok(Some(out.trim_end_matches(['\n', '\r']).to_string())),
            NOT_FOUND => Ok(None),
            _ => Err("the Keychain said no".to_string()),
        }
    }

    /// Deleting a key that is not there is fine.
    pub fn delete(&self, id: &str) -> Result<(), String> {
        match self.run(&["delete-generic-password", "-a", id, "-s", SERVICE], None)?.0 {
            0 | NOT_FOUND => Ok(()),
            _ => Err("the Keychain said no".to_string()),
        }
    }

    fn run(&self, args: &[&str], input: Option<&str>) -> Result<(i32, String), String> {
        let mut cmd = Command::new(&self.program);
        cmd.args(args).env_clear().stdout(Stdio::piped()).stderr(Stdio::null());
        for name in ["HOME", "USER"] {
            if let Some(v) = std::env::var_os(name) { cmd.env(name, v); }
        }
        cmd.stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() });
        let mut child = cmd.spawn().map_err(|_| "the Keychain program could not start".to_string())?;
        if let (Some(text), Some(mut pipe)) = (input, child.stdin.take()) {
            let _ = pipe.write_all(text.as_bytes());
        }
        let mut stdout = child.stdout.take().ok_or("the Keychain program has no output")?;
        let reader = std::thread::spawn(move || {
            let mut text = String::new();
            let _ = (&mut stdout).take(4096).read_to_string(&mut text);
            text
        });
        let start = Instant::now();
        let code = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status.code().unwrap_or(-1),
                Ok(None) if start.elapsed() < LIMIT => std::thread::sleep(Duration::from_millis(15)),
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err("the Keychain did not answer".to_string());
                }
            }
        };
        Ok((code, reader.join().unwrap_or_default()))
    }
}
