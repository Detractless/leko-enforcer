//! The small private file that lets `ask` reach the runner: its port, its password and the process
//! ids. It is mode 0600 and goes away when the runner ends. A leftover runner from an earlier
//! run is ended only when its command line really is the program we recorded.

use std::io::{Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{json, Value};

extern "C" {
    fn kill(pid: i32, sig: i32) -> i32;
}

pub const FILE_NAME: &str = "local-runner.json";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub id: String,
    pub port: u16,
    pub password: String,
    pub runner_pid: u32,
    pub program: String,
}

pub fn path_in(dir: &Path) -> PathBuf { dir.join(FILE_NAME) }

/// A fresh random password: 24 bytes from the system as hex.
pub fn fresh_password() -> std::io::Result<String> {
    let mut bytes = [0u8; 24];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

pub fn write(dir: &Path, rec: &Record) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join(format!("{FILE_NAME}.tmp"));
    let text = json!({ "id": rec.id, "port": rec.port, "password": rec.password, "runner_pid": rec.runner_pid, "program": rec.program }).to_string();
    let mut file = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&tmp)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    std::fs::rename(&tmp, path_in(dir))
}

pub fn read(dir: &Path) -> Option<Record> {
    let v: Value = serde_json::from_slice(&std::fs::read(path_in(dir)).ok()?).ok()?;
    Some(Record {
        id: v.get("id")?.as_str()?.to_string(),
        port: u16::try_from(v.get("port")?.as_u64()?).ok()?,
        password: v.get("password")?.as_str()?.to_string(),
        runner_pid: u32::try_from(v.get("runner_pid")?.as_u64()?).ok()?,
        program: v.get("program")?.as_str()?.to_string(),
    })
}

pub fn remove(dir: &Path) { let _ = std::fs::remove_file(path_in(dir)); }

/// Removes the file only while it still names the runner `runner_pid`: a later runner's record stays.
pub fn remove_own(dir: &Path, runner_pid: u32) { if read(dir).is_some_and(|r| r.runner_pid == runner_pid) { remove(dir); } }

/// Sends a signal to a whole process group.
pub fn signal_group(pid: u32, sig: i32) {
    if pid > 1 { unsafe { kill(-(pid as i32), sig); } }
}

pub fn is_alive(pid: u32) -> bool { pid > 1 && unsafe { kill(pid as i32, 0) } == 0 }

/// True when the process `pid` runs the program we recorded.
fn is_our_runner(rec: &Record) -> bool {
    let out = Command::new("/bin/ps").args(["-p", &rec.runner_pid.to_string(), "-o", "command="]).output();
    match out {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).contains(&rec.program),
        _ => false,
    }
}

/// Ends a leftover runner we recorded ourselves and removes the file. A process that is not our
/// runner is left alone. Returns true when a runner was ended.
pub fn sweep(dir: &Path) -> bool {
    let Some(rec) = read(dir) else { remove(dir); return false };
    let ours = is_alive(rec.runner_pid) && is_our_runner(&rec);
    if ours {
        signal_group(rec.runner_pid, 15);
        for _ in 0..30 {
            if !is_alive(rec.runner_pid) { break; }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        if is_alive(rec.runner_pid) { signal_group(rec.runner_pid, 9); }
    }
    remove(dir);
    ours
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn rec() -> Record { Record { id: "own-x".into(), port: 4321, password: "pw".into(), runner_pid: 999_999, program: "/nope/llama-server".into() } }

    #[test]
    fn the_record_is_private_reads_back_and_a_stranger_is_not_ended() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), &rec()).unwrap();
        assert_eq!(std::fs::metadata(path_in(dir.path())).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(read(dir.path()), Some(rec()));
        assert_ne!(fresh_password().unwrap(), fresh_password().unwrap());
        // Another run's record is left; the run's own is removed.
        remove_own(dir.path(), 999_998);
        assert_eq!(read(dir.path()), Some(rec()));
        remove_own(dir.path(), 999_999);
        assert_eq!(read(dir.path()), None);
        // This test process is alive but is not the recorded program: it must survive the sweep.
        let mut mine = rec();
        mine.runner_pid = std::process::id();
        write(dir.path(), &mine).unwrap();
        assert!(!sweep(dir.path()));
        assert!(read(dir.path()).is_none(), "the file is removed");
    }
}
