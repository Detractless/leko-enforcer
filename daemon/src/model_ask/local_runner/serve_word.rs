//! The `serve` word: starts the llama.cpp runner for one local model on a free loopback port with
//! a fresh password, writes the private record `ask` reads, prints one JSON line, and then holds
//! the runner until the input closes, a TERM signal comes or the runner exits. The runner has
//! its own process group and is always ended with the record removed.

use std::net::TcpListener;
use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use leko_core::model_catalog::{added_list, local_entry};

use super::{runner_find, runner_launch, runner_record};
use crate::fail::Fail;
use crate::options::Options;

extern "C" {
    fn signal(sig: i32, handler: usize) -> usize;
}

static STOP: AtomicBool = AtomicBool::new(false);

extern "C" fn on_signal(_sig: i32) { STOP.store(true, Ordering::SeqCst); }

fn free_port() -> Option<u16> {
    let listener = TcpListener::bind(("127.0.0.1", 0)).ok()?;
    listener.local_addr().ok().map(|a| a.port())
}

/// The program, or the one line that says llama.cpp is missing.
pub fn program(opts: &Options) -> Result<std::path::PathBuf, Fail> {
    runner_find::find(opts.local.llama_server.as_deref()).ok_or_else(|| Fail::new("no_runner", "llama.cpp is not installed on this Mac"))
}

/// The model file of a local entry.
pub fn model_file(opts: &Options, id: &str) -> Result<std::path::PathBuf, Fail> {
    let list = added_list::load(&opts.support_dir).map_err(|line| Fail { why: "list_broken", line, close: Vec::new() })?;
    let entry = list.find(id).ok_or_else(|| Fail::new("unknown_model", "that model is not in the list"))?;
    let path = match entry.kind.as_str() {
        local_entry::FILE => std::path::PathBuf::from(entry.text("path").unwrap_or("")),
        local_entry::HUB => opts.support_dir.join("models").join(id).join(entry.text("file").unwrap_or("")),
        _ => return Err(Fail::new("kind_unsupported", "that model does not run on this Mac")),
    };
    if !path.is_file() { return Err(Fail::new("no_file", "the model file is not there")); }
    Ok(path)
}

/// Starts the runner; a runner that exits within 1.5 seconds is tried again on another port.
fn start_runner(program: &std::path::Path, model: &std::path::Path) -> Result<(Child, u16, String), Fail> {
    for _ in 0..3 {
        let (Some(port), Ok(password)) = (free_port(), runner_record::fresh_password()) else { continue };
        let mut child = runner_launch::start(program, model, port, &password).map_err(|_| Fail::new("runner_failed", "the runner could not start"))?;
        let until = Instant::now() + Duration::from_millis(1500);
        let mut exited = false;
        while Instant::now() < until {
            if matches!(child.try_wait(), Ok(Some(_))) { exited = true; break; }
            std::thread::sleep(Duration::from_millis(50));
        }
        if !exited { return Ok((child, port, password)); }
    }
    Err(Fail::new("runner_failed", "the runner stopped as soon as it started"))
}

/// Ends the runner's whole group: TERM, up to 3 seconds, then KILL.
fn end_runner(child: &mut Child) {
    let pid = child.id();
    runner_record::signal_group(pid, 15);
    let until = Instant::now() + Duration::from_secs(3);
    while Instant::now() < until && matches!(child.try_wait(), Ok(None)) { std::thread::sleep(Duration::from_millis(50)); }
    if matches!(child.try_wait(), Ok(None)) { runner_record::signal_group(pid, 9); }
    let _ = child.wait();
}

pub fn run(opts: &Options, id: &str) -> Result<(), Fail> {
    let program = program(opts)?;
    let model = model_file(opts, id)?;
    runner_record::sweep(&opts.support_dir);
    let handler = on_signal as *const () as usize;
    for sig in [15, 2, 1] { unsafe { signal(sig, handler); } }
    let (mut child, port, password) = start_runner(&program, &model)?;
    let record = runner_record::Record { id: id.to_string(), port, password, runner_pid: child.id(), program: program.display().to_string() };
    if runner_record::write(&opts.support_dir, &record).is_err() {
        end_runner(&mut child);
        return Err(Fail::new("record_failed", "the runner file could not be written"));
    }
    println!("{}", serde_json::json!({ "ok": true, "id": id, "port": port }));
    let _ = std::io::Write::flush(&mut std::io::stdout());
    std::thread::spawn(|| {
        let _ = std::io::copy(&mut std::io::stdin(), &mut std::io::sink());
        STOP.store(true, Ordering::SeqCst);
    });
    let mut runner_left = false;
    while !STOP.load(Ordering::SeqCst) {
        if !matches!(child.try_wait(), Ok(None)) { runner_left = true; break; }
        std::thread::sleep(Duration::from_millis(100));
    }
    if !runner_left { end_runner(&mut child); } else { runner_record::signal_group(child.id(), 9); }
    runner_record::remove_own(&opts.support_dir, record.runner_pid);
    if runner_left { return Err(Fail::new("runner_exited", "the runner stopped")); }
    Ok(())
}
