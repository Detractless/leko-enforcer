//! A stand-in for the daemon's `GET /api/active-site`, on a local port that `LEKO_DAEMON_ADDR`
//! points at until the guard drops. It can name a domain, answer null, never answer, or be gone.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

pub enum Mode {
    /// Answers `{"domain": "<text>"}`.
    Domain(&'static str),
    /// Answers `{"domain": null}`.
    Null,
    /// Accepts the request and never answers.
    Hang,
    /// Nothing listens on the address.
    Gone,
}

pub struct FakeDaemon {
    stop: Arc<AtomicBool>,
    worker: Option<std::thread::JoinHandle<()>>,
}

/// Starts the stand-in and points `LEKO_DAEMON_ADDR` at it.
pub fn start(mode: Mode) -> FakeDaemon {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    std::env::set_var("LEKO_DAEMON_ADDR", addr.to_string());
    let stop = Arc::new(AtomicBool::new(false));
    if matches!(mode, Mode::Gone) {
        drop(listener);
        return FakeDaemon { stop, worker: None };
    }
    listener.set_nonblocking(true).unwrap();
    let flag = Arc::clone(&stop);
    let worker = std::thread::spawn(move || {
        let mut held = Vec::new();
        while !flag.load(Ordering::SeqCst) {
            let Ok((mut stream, _)) = listener.accept() else {
                std::thread::sleep(Duration::from_millis(5));
                continue;
            };
            stream.set_nonblocking(false).ok();
            stream.set_read_timeout(Some(Duration::from_millis(200))).ok();
            let mut request = [0u8; 1024];
            let _ = stream.read(&mut request);
            let body = match &mode {
                Mode::Domain(text) => format!("{{\"domain\":\"{text}\",\"seen_at\":1}}"),
                Mode::Null => "{\"domain\":null}".to_string(),
                _ => {
                    held.push(stream);
                    continue;
                }
            };
            let reply = format!("HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{body}", body.len());
            let _ = stream.write_all(reply.as_bytes());
        }
    });
    FakeDaemon { stop, worker: Some(worker) }
}

impl Drop for FakeDaemon {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
        std::env::remove_var("LEKO_DAEMON_ADDR");
    }
}
