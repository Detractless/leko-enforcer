//! The website of the tab in front: a browser must be the front app, and the daemon must name the
//! page it judged last within 300 ms. Anything else is "no active site" and the caller falls back
//! to the normal site question.

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

use leko_core::services::usage_days::normalize_domain;

use crate::dialog::candidates::front_app;

const ANSWER_LIMIT: Duration = Duration::from_millis(300);
const DEFAULT_ADDR: &str = "127.0.0.1:8765";

/// The daemon address: `LEKO_DAEMON_ADDR` (host:port) or the local default.
fn daemon_addr() -> String {
    std::env::var("LEKO_DAEMON_ADDR").ok().filter(|v| !v.trim().is_empty()).unwrap_or_else(|| DEFAULT_ADDR.to_string())
}

/// The domain of the front browser tab, or None when no browser is in front, the daemon does not
/// answer in time, it holds no page or the page is not a web address.
pub fn domain() -> Option<String> {
    if !front_app::browser_in_front() {
        return None;
    }
    let found = fetch_from(&daemon_addr(), ANSWER_LIMIT)?;
    found.contains('.').then_some(found)
}

fn fetch_from(addr: &str, limit: Duration) -> Option<String> {
    let started = Instant::now();
    let target = addr.to_socket_addrs().ok()?.next()?;
    let mut stream = TcpStream::connect_timeout(&target, limit).ok()?;
    let left = |started: Instant| limit.checked_sub(started.elapsed()).filter(|d| !d.is_zero());
    stream.set_write_timeout(left(started)).ok()?;
    let request = format!("GET /api/active-site HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\nAccept: application/json\r\n\r\n");
    stream.write_all(request.as_bytes()).ok()?;
    let mut raw = Vec::new();
    let mut chunk = [0u8; 1024];
    loop {
        stream.set_read_timeout(Some(left(started)?)).ok()?;
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => raw.extend_from_slice(&chunk[..n]),
            Err(_) => return None,
        }
        if raw.len() > 16 * 1024 {
            return None;
        }
    }
    domain_of(&String::from_utf8_lossy(&raw))
}

fn domain_of(text: &str) -> Option<String> {
    let (head, body) = text.split_once("\r\n\r\n")?;
    if !head.lines().next()?.contains(" 200") {
        return None;
    }
    let value: serde_json::Value = serde_json::from_str(body.trim()).ok()?;
    normalize_domain(value.get("domain")?.as_str()?)
}
