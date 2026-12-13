//! The only file that starts a child process. One call: an empty temp folder, a short
//! environment, the words on stdin, its own process group. A timeout or a cancel kills the whole
//! group, and so does a normal exit, so no helper outlives the call.

use std::io::{Read, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use super::settings::Settings;

extern "C" {
    fn kill(pid: i32, sig: i32) -> i32;
}

/// What one call needs. `{tmp}` in an argument, the stdin text or the output file is the temp folder.
pub struct Call<'a> {
    pub cli: &'a Path,
    pub args: Vec<String>,
    pub stdin: String,
    pub env: Vec<(String, String)>,
    pub timeout: Duration,
    pub max_bytes: usize,
    pub output_file: Option<String>,
    pub cancelled: &'a dyn Fn() -> bool,
}

#[derive(Debug)]
pub enum Outcome {
    Done { code: Option<i32>, stdout: String, stderr: String, file: Option<String> },
    Timeout,
    Cancelled,
    SpawnFail(String),
}

/// Who is asking: a live turn or the grader.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Live,
    Grade,
}

/// Runs the prompt through the CLI with the role's model, effort, extra arguments and timeout.
/// The arguments are the policy's, in order: its list, the role's extra ones, then the tail.
pub fn invoke(settings: &Settings, cli: &Path, role: Role, prompt: &str, cancelled: &dyn Fn() -> bool) -> Outcome {
    let (model, effort, extra, ms) = match role {
        Role::Live => (&settings.live_model, &settings.live_effort, &settings.live_extra_args, settings.live_timeout_ms),
        Role::Grade => (&settings.grader_model, &settings.grader_effort, &settings.grader_extra_args, settings.grade_timeout_ms),
    };
    let fill = |arg: &String| arg.replace("{model}", model).replace("{effort}", effort).replace("{system}", &settings.system_prompt);
    let args = settings.args.iter().chain(extra).chain(&settings.args_tail).map(fill).collect();
    let stdin = if settings.stdin_template.is_empty() {
        prompt.to_string()
    } else {
        settings.stdin_template.replace("{prompt}", &serde_json::to_string(prompt).unwrap_or_default())
    };
    let mut env: Vec<(String, String)> = settings.env_allow.iter().filter_map(|k| std::env::var(k).ok().map(|v| (k.clone(), v))).collect();
    env.push(("PATH".to_string(), super::cli_finder::path_value(settings)));
    let output_file = (!settings.output_file.is_empty()).then(|| settings.output_file.clone());
    run(&Call { cli, args, stdin, env, timeout: Duration::from_millis(ms), max_bytes: settings.max_output_bytes, output_file, cancelled })
}

static NEXT: AtomicU64 = AtomicU64::new(0);

fn make_folder() -> std::io::Result<PathBuf> {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("leko-teacher-{}-{}-{nanos}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst)));
    std::fs::create_dir(&dir)?;
    Ok(dir)
}

fn kill_group(pid: u32) {
    // SAFETY: a plain signal to the group this call created; no memory is touched.
    unsafe {
        kill(-(pid as i32), 9);
    }
}

fn read_capped(mut pipe: impl Read + Send + 'static, max: usize) -> mpsc::Receiver<String> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut kept = Vec::new();
        let mut buf = [0u8; 8192];
        while let Ok(n) = pipe.read(&mut buf) {
            if n == 0 {
                break;
            }
            let room = max.saturating_sub(kept.len());
            kept.extend_from_slice(&buf[..n.min(room)]);
        }
        let _ = tx.send(String::from_utf8_lossy(&kept).into_owned());
    });
    rx
}

fn collect(rx: mpsc::Receiver<String>) -> String {
    rx.recv_timeout(Duration::from_millis(500)).unwrap_or_default()
}

/// Runs the call to its end, its timeout or its cancel.
pub fn run(call: &Call) -> Outcome {
    let folder = match make_folder() {
        Ok(dir) => dir,
        Err(e) => return Outcome::SpawnFail(e.to_string()),
    };
    let tmp = folder.to_string_lossy().into_owned();
    let outcome = run_in(call, &folder, &tmp);
    let _ = std::fs::remove_dir_all(&folder);
    outcome
}

fn run_in(call: &Call, folder: &Path, tmp: &str) -> Outcome {
    let mut command = Command::new(call.cli);
    command.args(call.args.iter().map(|a| a.replace("{tmp}", tmp)));
    command.current_dir(folder).env_clear().envs(call.env.iter().map(|(k, v)| (k, v)));
    command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).process_group(0);
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(e) => return Outcome::SpawnFail(e.to_string()),
    };
    let pid = child.id();
    if let Some(mut stdin) = child.stdin.take() {
        let words = call.stdin.replace("{tmp}", tmp);
        thread::spawn(move || {
            let _ = stdin.write_all(words.as_bytes());
        });
    }
    let out = child.stdout.take().map(|p| read_capped(p, call.max_bytes));
    let err = child.stderr.take().map(|p| read_capped(p, call.max_bytes));
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {}
            Err(_) => break None,
        }
        let end = if (call.cancelled)() {
            Some(Outcome::Cancelled)
        } else if started.elapsed() >= call.timeout {
            Some(Outcome::Timeout)
        } else {
            None
        };
        if let Some(end) = end {
            kill_group(pid);
            let _ = child.wait();
            return end;
        }
        thread::sleep(Duration::from_millis(10));
    };
    kill_group(pid);
    let _ = child.wait();
    let file = call.output_file.as_ref().and_then(|name| std::fs::read_to_string(name.replace("{tmp}", tmp)).ok());
    Outcome::Done {
        code: status.and_then(|s| s.code()),
        stdout: out.map(collect).unwrap_or_default(),
        stderr: err.map(collect).unwrap_or_default(),
        file,
    }
}
