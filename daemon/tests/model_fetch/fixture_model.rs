//! A made-up model the engine's folder check accepts, the model list that names it, and the
//! command that runs the worker against a test server. Everything lives in a temporary folder.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

pub const ID: &str = "tiny";
pub const FOLDER: &str = "tiny-route";
pub const REVISION: &str = "89abcdef0123456789abcdef0123456789abcdef";
pub const WEIGHTS: &str = "model.onnx";

pub fn sha_hex(bytes: &[u8]) -> String { Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect() }

pub struct Fixture {
    pub tmp: tempfile::TempDir,
    pub files: Vec<(String, Vec<u8>)>,
}

impl Fixture {
    /// The model with `weights` bytes of weights; `leave_out` names files the list does not hold.
    pub fn new(weights: usize, leave_out: &[&str]) -> Fixture {
        let weights: Vec<u8> = (0..weights).map(|i| (i * 31 % 251) as u8).collect();
        let tokenizer = b"{}".to_vec();
        let config = br#"{"format_version":1,"backbone":"b","pooling":"mean","max_len":8,"trunc_head":2,"temperature":1.0,"model_name":"m","codes":["a"]}"#.to_vec();
        let entry = |name: &str, role: &str, bytes: &[u8]| format!(r#""{name}":{{"role":"{role}","bytes":{},"sha256":"{}"}}"#, bytes.len(), sha_hex(bytes));
        let parts = [entry("tokenizer.json", "tokenizer", &tokenizer), entry("decision_config.json", "config", &config), entry(WEIGHTS, "model", &weights)];
        let manifest = format!(r#"{{"format_version":1,"model_name":"m","files":{{{}}}}}"#, parts.join(",")).into_bytes();
        let all = vec![("tokenizer.json", tokenizer), ("decision_config.json", config), (WEIGHTS, weights), ("manifest.json", manifest)];
        let files = all.into_iter().filter(|(n, _)| !leave_out.contains(n)).map(|(n, b)| (n.to_string(), b)).collect();
        let fixture = Fixture { tmp: tempfile::tempdir().unwrap(), files };
        std::fs::write(fixture.catalog(), fixture.catalog_text()).unwrap();
        fixture
    }

    fn catalog_text(&self) -> String {
        let mut text = format!("[[model]]\nid = \"{ID}\"\nname = \"Tiny\"\nrepo = \"owner/tiny\"\nrevision = \"{REVISION}\"\nfolder = \"{FOLDER}\"\nkind = \"route\"\n");
        for (name, bytes) in &self.files {
            text += &format!("[[model.file]]\nname = \"{name}\"\nbytes = {}\nsha256 = \"{}\"\n", bytes.len(), sha_hex(bytes));
        }
        text
    }

    pub fn catalog(&self) -> PathBuf { self.tmp.path().join("catalog.toml") }
    pub fn models(&self) -> PathBuf { self.tmp.path().join("models") }
    pub fn final_dir(&self) -> PathBuf { self.models().join(FOLDER) }
    pub fn partial(&self) -> PathBuf { self.models().join(format!("{FOLDER}.partial")) }
    pub fn body(&self, name: &str) -> Vec<u8> { self.files.iter().find(|(n, _)| n == name).unwrap().1.clone() }
    pub fn path_of(&self, name: &str) -> String { format!("/owner/tiny/resolve/{REVISION}/{name}") }

    /// Every file at its address, as a server would hold it.
    pub fn served(&self) -> Vec<(String, Vec<u8>)> { self.files.iter().map(|(n, b)| (self.path_of(n), b.clone())).collect() }

    /// The worker command: stdin, stdout and stderr are pipes, so a closed stdin is a real stop.
    pub fn command(&self, base: &str, extra: &[&str]) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_leko-model-fetch"));
        cmd.arg(ID).arg("--models-dir").arg(self.models()).arg("--base-url").arg(base).arg("--catalog").arg(self.catalog()).args(extra);
        cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        cmd
    }

    /// Runs the worker to its end with the input held open until then.
    pub fn run(&self, base: &str, extra: &[&str]) -> Output {
        let mut child = self.command(base, extra).spawn().unwrap();
        let stdin = child.stdin.take();
        let out = wait_with_limit(child, Duration::from_secs(60));
        drop(stdin);
        out
    }

    /// Every file under `dir` with its bytes and change time, for "nothing changed" checks.
    pub fn snapshot(dir: &Path) -> Vec<(PathBuf, Vec<u8>, std::time::SystemTime)> {
        let mut all = Vec::new();
        let mut todo = vec![dir.to_path_buf()];
        while let Some(d) = todo.pop() {
            for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                let p = e.path();
                if p.is_dir() { todo.push(p); } else { all.push((p.clone(), std::fs::read(&p).unwrap(), e.metadata().unwrap().modified().unwrap())); }
            }
        }
        all.sort();
        all
    }
}

/// Waits for the worker (reading its output) and fails the test if it takes longer than `limit`.
pub fn wait_with_limit(child: Child, limit: Duration) -> Output {
    let (tx, rx) = std::sync::mpsc::channel();
    let pid = child.id();
    std::thread::spawn(move || { let _ = tx.send(child.wait_with_output()); });
    match rx.recv_timeout(limit) {
        Ok(out) => out.unwrap(),
        Err(_) => {
            let _ = Command::new("kill").arg("-9").arg(pid.to_string()).status();
            panic!("the worker did not end within {limit:?}");
        }
    }
}

/// Starts the worker against a server that sends part of the weights and then hangs, and waits
/// until that part is on disk in the side folder. The caller stops the worker.
pub fn start_hung(fixture: &Fixture, send: usize) -> (Child, crate::test_server::Server) {
    let (path, body, others) = (fixture.path_of(WEIGHTS), fixture.body(WEIGHTS), fixture.served());
    let server = crate::test_server::Server::start(Vec::new(), move |req| {
        if req.path == path { crate::test_server::Reply::Cut { body: body.clone(), send, hang: true } }
        else { let (_, b) = others.iter().find(|(p, _)| *p == req.path).unwrap(); crate::test_server::Reply::File { body: b.clone(), honor_range: true } }
    });
    let child = fixture.command(&server.url, &[]).spawn().unwrap();
    let on_disk = fixture.partial().join(WEIGHTS);
    let start = Instant::now();
    while std::fs::metadata(&on_disk).map(|m| m.len()).unwrap_or(0) < send as u64 {
        assert!(start.elapsed() < Duration::from_secs(20), "the part never reached the disk");
        std::thread::sleep(Duration::from_millis(50));
    }
    (child, server)
}

/// A loopback address where nothing listens.
pub fn dead_address() -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    format!("http://{}", listener.local_addr().unwrap())
}
