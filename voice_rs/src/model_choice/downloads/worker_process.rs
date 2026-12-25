//! Starts the download worker in its own process group and ends it with every child it has: close
//! its input, ask it to stop, wait about 2 seconds, then end the whole group.

use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, ChildStderr, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

extern "C" {
    fn killpg(pgrp: i32, sig: i32) -> i32;
}

const SIGTERM: i32 = 15;
const SIGKILL: i32 = 9;
const GRACE: Duration = Duration::from_secs(2);

pub struct Worker {
    pub child: Child,
    pub stdin: ChildStdin,
    pub stdout: ChildStdout,
    pub stderr: ChildStderr,
    /// The group id, which is the process id of the worker.
    pub pgid: i32,
}

/// Starts `program <id> <extra...>`. The id was checked against the model list by the caller.
pub fn spawn(program: &Path, id: &str, extra: &[String]) -> Result<Worker, String> {
    if !program.is_file() { return Err(format!("{} was not found", program.display())); }
    let mut child = Command::new(program).arg(id).args(extra).process_group(0).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    let pgid = child.id() as i32;
    match (child.stdin.take(), child.stdout.take(), child.stderr.take()) {
        (Some(stdin), Some(stdout), Some(stderr)) => Ok(Worker { child, stdin, stdout, stderr, pgid }),
        _ => { let _ = child.kill(); Err("the worker pipes were not made".to_string()) }
    }
}

fn signal(pgid: i32, sig: i32) {
    if pgid > 1 {
        // SAFETY: killpg only sends a signal to the group the worker started.
        unsafe { killpg(pgid, sig); }
    }
}

/// Ends any process still left in the group.
pub fn end_group(pgid: i32) { signal(pgid, SIGKILL); }

/// The stop: close the input, ask the group to end, wait up to 2 seconds for the worker to be
/// gone (`exited` is set by whoever waits for it), then end whatever is left.
pub fn stop_group(pgid: i32, stdin: Option<ChildStdin>, exited: &AtomicBool) {
    drop(stdin);
    signal(pgid, SIGTERM);
    let start = Instant::now();
    while !exited.load(Ordering::SeqCst) && start.elapsed() < GRACE {
        std::thread::sleep(Duration::from_millis(20));
    }
    end_group(pgid);
}
