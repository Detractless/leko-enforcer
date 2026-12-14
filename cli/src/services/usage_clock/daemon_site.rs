//! Asks the daemon which web page was judged last. One plain HTTP GET with a hard 300 ms limit,
//! so a slow or missing daemon never holds up a tick.

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

use leko_core::services::usage_days::normalize_domain;

pub const DAEMON_ANSWER_LIMIT: Duration = Duration::from_millis(300);
const DEFAULT_ADDR: &str = "127.0.0.1:8765";

/// The daemon address: `LEKO_DAEMON_ADDR` (host:port) or the local default.
pub fn daemon_addr() -> String {
    std::env::var("LEKO_DAEMON_ADDR").ok().filter(|v| !v.trim().is_empty()).unwrap_or_else(|| DEFAULT_ADDR.to_string())
}

/// The last page domain the daemon holds, or `None` when it has none or does not answer in time.
pub fn fetch_domain() -> Option<String> {
    fetch_domain_from(&daemon_addr(), DAEMON_ANSWER_LIMIT)
}

pub fn fetch_domain_from(addr: &str, limit: Duration) -> Option<String> {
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
    domain_from_response(&String::from_utf8_lossy(&raw))
}

fn domain_from_response(text: &str) -> Option<String> {
    let (head, body) = text.split_once("\r\n\r\n")?;
    if !head.lines().next()?.contains(" 200") {
        return None;
    }
    let value: serde_json::Value = serde_json::from_str(body.trim()).ok()?;
    normalize_domain(value.get("domain")?.as_str()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_domain_and_ignores_null_and_errors() {
        let ok = "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\n\r\n{\"domain\":\"youtube.com\",\"seen_at\":1}";
        assert_eq!(domain_from_response(ok).as_deref(), Some("youtube.com"));
        assert_eq!(domain_from_response("HTTP/1.1 200 OK\r\n\r\n{\"domain\":null}"), None);
        assert_eq!(domain_from_response("HTTP/1.1 404 Not Found\r\n\r\n{\"domain\":\"a.com\"}"), None);
        assert_eq!(domain_from_response("garbage"), None);
    }
}
