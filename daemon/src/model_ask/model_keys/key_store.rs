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
        // The password goes as lowercase hex (`-X`), so no space, quote or backslash can break the line.
        let hex: String = key.bytes().map(|b| format!("{b:02x}")).collect();
        let line = format!("add-generic-password -U -a {id} -s {SERVICE} -X {hex}\n");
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn a_key_with_spaces_quotes_or_a_backslash_is_saved_as_typed_and_cannot_break_the_line() {
        let dir = tempfile::tempdir().unwrap();
        let (seen, hex_file) = (dir.path().join("seen.txt"), dir.path().join("hex.txt"));
        // A stand-in `security`: `-i` records the one line it is given; a find prints the hex's bytes back.
        let script = format!(
            "#!/bin/sh\nif [ \"$1\" = \"-i\" ]; then cat > '{s}'; sed -n 's/.* -X \\([0-9a-f]*\\)$/\\1/p' '{s}' > '{h}'; exit 0; fi\nxxd -r -p '{h}'; exit 0\n",
            s = seen.display(), h = hex_file.display());
        let program = dir.path().join("fake-security");
        std::fs::write(&program, script).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        let store = KeyStore::with_tool(program);
        for key in ["sk a b", "sk\"quoted\"", "sk'one'", "a\\b\\", "x\" -w \"y; delete-generic-password -a z", "  inner  spaces  "] {
            store.save("m1", key).unwrap_or_else(|e| panic!("{key:?}: {e}"));
            let line = std::fs::read_to_string(&seen).unwrap();
            assert_eq!(line.lines().count(), 1, "one line, however odd the key");
            assert!(line.starts_with("add-generic-password -U -a m1 -s com.leko.model-key -X "), "{line}");
            assert!(!line.contains(key) || key.chars().all(|c| c.is_ascii_hexdigit()), "the key's own letters are not in the line");
            assert!(line.trim_end().rsplit(' ').next().unwrap().chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()), "lowercase hex only");
            assert_eq!(store.read("m1").unwrap().as_deref(), Some(key), "what was saved is what comes back");
        }
    }
}
