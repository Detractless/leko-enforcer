//! A small web server on a loopback address for the download tests. It answers from a function
//! the test gives it, writes down every request, and can send a file whole, cut it short, hang,
//! redirect, answer with an error or send bytes without end.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct Req {
    pub path: String,
    /// Header names in lower case.
    pub headers: Vec<(String, String)>,
}

impl Req {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }
}

pub enum Reply {
    /// The whole file; with `honor_range` a resume request gets only the rest.
    File { body: Vec<u8>, honor_range: bool },
    Status(u16, String),
    Redirect(String),
    /// Headers for the whole body, `send` bytes of it, then silence (`hang`) or a closed line.
    Cut { body: Vec<u8>, send: usize, hang: bool },
    /// The first `body` bytes and then more bytes for ever.
    Endless(Vec<u8>),
    /// Accepts the request and never answers.
    Hang,
}

pub struct Server {
    pub url: String,
    log: Arc<Mutex<Vec<Req>>>,
    conns: Arc<AtomicUsize>,
}

impl Server {
    pub fn start(extra_headers: Vec<String>, handler: impl Fn(&Req) -> Reply + Send + Sync + 'static) -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let (log, conns) = (Arc::new(Mutex::new(Vec::new())), Arc::new(AtomicUsize::new(0)));
        let (handler, extra) = (Arc::new(handler), Arc::new(extra_headers));
        let (log2, conns2) = (log.clone(), conns.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                conns2.fetch_add(1, Ordering::SeqCst);
                let (log, handler, extra) = (log2.clone(), handler.clone(), extra.clone());
                std::thread::spawn(move || serve_one(stream, &log, &*handler, &extra));
            }
        });
        Server { url, log, conns }
    }

    /// Serves every listed file at its path.
    pub fn serving(files: Vec<(String, Vec<u8>)>, honor_range: bool) -> Server {
        Server::start(Vec::new(), move |req| match files.iter().find(|(p, _)| *p == req.path) {
            Some((_, body)) => Reply::File { body: body.clone(), honor_range },
            None => Reply::Status(404, "<html>not here</html>".to_string()),
        })
    }

    pub fn requests(&self) -> Vec<Req> { self.log.lock().unwrap().clone() }
    pub fn hits(&self) -> usize { self.log.lock().unwrap().len() }
    /// Connections made, also those that never sent a whole request.
    pub fn connections(&self) -> usize { self.conns.load(Ordering::SeqCst) }
}

fn read_request(stream: &mut TcpStream) -> Option<Req> {
    let mut data = Vec::new();
    let mut buf = [0u8; 1024];
    while !data.windows(4).any(|w| w == b"\r\n\r\n") {
        let n = stream.read(&mut buf).ok()?;
        if n == 0 || data.len() > 65536 { return None; }
        data.extend_from_slice(&buf[..n]);
    }
    let text = String::from_utf8_lossy(&data).to_string();
    let mut lines = text.split("\r\n");
    let path = lines.next()?.split_whitespace().nth(1)?.to_string();
    let headers = lines.filter_map(|l| l.split_once(':')).map(|(n, v)| (n.trim().to_ascii_lowercase(), v.trim().to_string())).collect();
    Some(Req { path, headers })
}

fn head(code: u16, extra: &[String], more: &str) -> String {
    format!("HTTP/1.1 {code} X\r\n{}{more}Connection: close\r\n\r\n", extra.iter().map(|h| format!("{h}\r\n")).collect::<String>())
}

fn serve_one(mut stream: TcpStream, log: &Mutex<Vec<Req>>, handler: &(dyn Fn(&Req) -> Reply + Send + Sync), extra: &[String]) {
    let Some(req) = read_request(&mut stream) else { return };
    log.lock().unwrap().push(req.clone());
    let _ = match handler(&req) {
        Reply::File { body, honor_range } => {
            let from = req.header("range").and_then(|r| r.strip_prefix("bytes=")).and_then(|r| r.trim_end_matches('-').parse::<usize>().ok());
            match from {
                Some(n) if honor_range && n > 0 && n <= body.len() => {
                    let more = format!("Content-Length: {}\r\nContent-Range: bytes {n}-{}/{}\r\n", body.len() - n, body.len() - 1, body.len());
                    stream.write_all(head(206, extra, &more).as_bytes()).and_then(|_| stream.write_all(&body[n..]))
                }
                _ => stream.write_all(head(200, extra, &format!("Content-Length: {}\r\n", body.len())).as_bytes()).and_then(|_| stream.write_all(&body)),
            }
        }
        Reply::Status(code, text) => stream.write_all(head(code, extra, &format!("Content-Length: {}\r\n", text.len())).as_bytes()).and_then(|_| stream.write_all(text.as_bytes())),
        Reply::Redirect(to) => stream.write_all(head(302, extra, &format!("Location: {to}\r\nContent-Length: 0\r\n")).as_bytes()),
        Reply::Cut { body, send, hang } => {
            let r = stream.write_all(head(200, extra, &format!("Content-Length: {}\r\n", body.len())).as_bytes()).and_then(|_| stream.write_all(&body[..send.min(body.len())])).and_then(|_| stream.flush());
            if hang { std::thread::sleep(Duration::from_secs(120)); }
            r
        }
        Reply::Endless(first) => {
            let r = stream.write_all(head(200, extra, "").as_bytes()).and_then(|_| stream.write_all(&first));
            let more = [7u8; 4096];
            let mut r = r;
            while r.is_ok() { r = stream.write_all(&more); }
            r
        }
        Reply::Hang => { std::thread::sleep(Duration::from_secs(120)); Ok(()) }
    };
}
