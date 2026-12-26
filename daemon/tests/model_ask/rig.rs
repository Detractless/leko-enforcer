//! The lab of the `leko-model-ask` tests: a web server on a loopback address that the tests write,
//! a stand-in for the Keychain program that keeps keys in a temporary folder and writes down how
//! it was called, and the program run under a nearly empty environment. No test reaches the
//! internet or the real Keychain, and every folder is a temporary one.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct Req {
    pub method: String,
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

impl Req {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }
    pub fn json(&self) -> serde_json::Value { serde_json::from_str(&self.body).unwrap_or_default() }
}

pub enum Reply {
    Json(u16, String),
    Redirect(String),
    /// Waits, then answers.
    Slow(u64, u16, String),
    /// Accepts the request and never answers.
    Hang,
}

pub struct Server {
    pub url: String,
    log: Arc<Mutex<Vec<Req>>>,
}

fn read_request(stream: &mut TcpStream) -> Option<Req> {
    let (mut data, mut buf) = (Vec::new(), [0u8; 2048]);
    let end = loop {
        if let Some(i) = data.windows(4).position(|w| w == b"\r\n\r\n") { break i + 4; }
        let n = stream.read(&mut buf).ok()?;
        if n == 0 || data.len() > 1 << 20 { return None; }
        data.extend_from_slice(&buf[..n]);
    };
    let head = String::from_utf8_lossy(&data[..end]).to_string();
    let mut lines = head.split("\r\n");
    let mut first = lines.next()?.split_whitespace();
    let (method, path) = (first.next()?.to_string(), first.next()?.to_string());
    let headers: Vec<(String, String)> = lines.filter_map(|l| l.split_once(':')).map(|(n, v)| (n.trim().to_ascii_lowercase(), v.trim().to_string())).collect();
    let want: usize = headers.iter().find(|(n, _)| n == "content-length").and_then(|(_, v)| v.parse().ok()).unwrap_or(0);
    while data.len() < end + want {
        let n = stream.read(&mut buf).ok()?;
        if n == 0 { break; }
        data.extend_from_slice(&buf[..n]);
    }
    Some(Req { method, path, headers, body: String::from_utf8_lossy(&data[end..]).to_string() })
}

fn answer(stream: &mut TcpStream, code: u16, body: &str, extra: &str) {
    let head = format!("HTTP/1.1 {code} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{extra}Connection: close\r\n\r\n", body.len());
    let _ = stream.write_all(head.as_bytes()).and_then(|_| stream.write_all(body.as_bytes()));
}

impl Server {
    pub fn start(handler: impl Fn(&Req) -> Reply + Send + Sync + 'static) -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let (log, handler) = (Arc::new(Mutex::new(Vec::new())), Arc::new(handler));
        let log2 = log.clone();
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let (log, handler) = (log2.clone(), handler.clone());
                std::thread::spawn(move || {
                    let Some(req) = read_request(&mut stream) else { return };
                    log.lock().unwrap().push(req.clone());
                    match handler(&req) {
                        Reply::Json(code, body) => answer(&mut stream, code, &body, ""),
                        Reply::Redirect(to) => answer(&mut stream, 302, "", &format!("Location: {to}\r\n")),
                        Reply::Slow(ms, code, body) => { std::thread::sleep(Duration::from_millis(ms)); answer(&mut stream, code, &body, ""); }
                        Reply::Hang => std::thread::sleep(Duration::from_secs(60)),
                    }
                });
            }
        });
        Server { url, log }
    }

    pub fn requests(&self) -> Vec<Req> { self.log.lock().unwrap().clone() }
    pub fn hits(&self) -> usize { self.log.lock().unwrap().len() }
}

/// An address where nothing listens.
pub fn dead_address() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    format!("http://{}", listener.local_addr().unwrap())
}

pub fn write_script(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// Keeps keys as files, answers like `security` (44 for a missing item) and writes down every
/// call: its words in `calls.log` and its environment in `env.log`. A `locked` file makes it refuse.
const FAKE_SECURITY: &str = r#"#!/bin/sh
D="$(dirname "$0")"
echo "ARGS: $*" >> "$D/calls.log"
env >> "$D/env.log"
mkdir -p "$D/keys"
if [ -f "$D/locked" ]; then exit 36; fi
set -f
case "$1" in
  -i) while IFS= read -r line; do
        set -- $line
        if [ "$1" = add-generic-password ]; then
          key="$8"; key="${key#\"}"; key="${key%\"}"
          if [ "$7" = -X ]; then printf '%s' "$key" | xxd -r -p > "$D/keys/$4"; echo >> "$D/keys/$4"
          else printf '%s\n' "$key" > "$D/keys/$4"; fi
        fi
      done; exit 0 ;;
  find-generic-password) [ -f "$D/keys/$3" ] && { cat "$D/keys/$3"; exit 0; }; exit 44 ;;
  delete-generic-password) [ -f "$D/keys/$3" ] && { rm "$D/keys/$3"; exit 0; }; exit 44 ;;
esac
exit 1
"#;

pub struct Lab {
    pub tmp: tempfile::TempDir,
    pub support: PathBuf,
    pub fake: PathBuf,
}

pub fn text(bytes: &[u8]) -> String { String::from_utf8_lossy(bytes).to_string() }

impl Lab {
    pub fn new() -> Lab {
        let tmp = tempfile::tempdir().unwrap();
        let fake = tmp.path().join("fake-security").join("security");
        write_script(&fake, FAKE_SECURITY);
        let support = tmp.path().join("support");
        std::fs::create_dir_all(&support).unwrap();
        Lab { tmp, support, fake }
    }

    pub fn keys_dir(&self) -> PathBuf { self.fake.parent().unwrap().join("keys") }
    pub fn stored_keys(&self) -> Vec<String> {
        let Ok(rows) = std::fs::read_dir(self.keys_dir()) else { return Vec::new() };
        let mut ids: Vec<String> = rows.map(|e| e.unwrap().file_name().to_string_lossy().to_string()).collect();
        ids.sort();
        ids
    }
    pub fn key_of(&self, id: &str) -> Option<String> {
        std::fs::read_to_string(self.keys_dir().join(id)).ok().map(|t| t.trim().to_string())
    }
    pub fn list_file(&self) -> PathBuf { self.support.join("added-models.json") }
    pub fn list_ids(&self) -> Vec<String> {
        let Ok(text) = std::fs::read_to_string(self.list_file()) else { return Vec::new() };
        let doc: serde_json::Value = serde_json::from_str(&text).unwrap();
        doc["models"].as_array().unwrap().iter().map(|m| m["id"].as_str().unwrap().to_string()).collect()
    }

    /// The program with its words, the list folder and the stand-in for the Keychain program.
    pub fn command(&self, words: &[&str], base: Option<&str>, extra: &[&str]) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_leko-model-ask"));
        cmd.args(words).args(["--support-dir", self.support.to_str().unwrap(), "--key-tool", self.fake.to_str().unwrap()]);
        if let Some(b) = base { cmd.args(["--base-url", b]); }
        cmd.args(extra).env_clear().env("HOME", self.tmp.path()).env("USER", "tester").env("PATH", "/usr/bin:/bin");
        cmd
    }

    pub fn run(&self, words: &[&str], base: Option<&str>, extra: &[&str], input: &str) -> Output {
        let mut child = self.command(words, base, extra).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
        child.wait_with_output().unwrap()
    }

    pub fn add(&self, base: Option<&str>, request: &serde_json::Value) -> Output { self.run(&["add"], base, &[], &request.to_string()) }
    pub fn ask(&self, id: &str, base: Option<&str>, extra: &[&str], prompt: &str) -> Output { self.run(&["ask", id], base, extra, prompt) }
}

pub fn key_request(service: &str, model: &str, key: &str) -> serde_json::Value {
    serde_json::json!({ "kind": "key", "service": service, "model": model, "key": key })
}

/// The one JSON line of a result.
pub fn json_out(out: &Output) -> serde_json::Value {
    serde_json::from_str(text(&out.stdout).trim()).unwrap_or_else(|_| panic!("stdout is not one JSON line: {:?} / {:?}", text(&out.stdout), text(&out.stderr)))
}

pub fn list_reply(names: &[&str]) -> Reply {
    let rows: Vec<serde_json::Value> = names.iter().map(|n| serde_json::json!({ "id": n })).collect();
    Reply::Json(200, serde_json::json!({ "data": rows }).to_string())
}
