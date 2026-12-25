//! The Mac's memory and the free disk space, in bytes. A test can give both. A value that cannot
//! be read refuses the model: it is never guessed.

use std::path::Path;
use std::process::Command;

use crate::fail::Fail;
use crate::options::Options;

fn memory_now() -> Option<u64> {
    let out = Command::new("/usr/sbin/sysctl").args(["-n", "hw.memsize"]).output().ok()?;
    String::from_utf8_lossy(&out.stdout).trim().parse().ok()
}

fn free_now(path: &Path) -> Option<u64> {
    let mut at = path;
    while !at.exists() { at = at.parent()?; }
    let out = Command::new("/bin/df").args(["-k", "-P"]).arg(at).output().ok()?;
    let kb: u64 = String::from_utf8_lossy(&out.stdout).lines().nth(1)?.split_whitespace().nth(3)?.parse().ok()?;
    Some(kb.saturating_mul(1024))
}

fn unread() -> Fail { Fail::new("no_limits", "the memory or the free space of this Mac could not be read") }

/// The memory of this Mac, or the test value.
pub fn memory(opts: &Options) -> Result<u64, Fail> {
    opts.local.memory_bytes.or_else(memory_now).filter(|m| *m > 0).ok_or_else(unread)
}

/// (memory, free disk) of this Mac, or of the test values.
pub fn read(opts: &Options) -> Result<(u64, u64), Fail> {
    let free = opts.local.free_bytes.or_else(|| free_now(&opts.support_dir)).ok_or_else(unread)?;
    Ok((memory(opts)?, free))
}

/// True when a model file of `bytes` stays within 40 percent of `memory`.
pub fn fits_memory(bytes: u64, memory: u64) -> bool { (bytes as u128) * 100 <= (memory as u128) * 40 }

/// The refusal of a model that does not.
pub fn over_memory() -> Fail { Fail::new("no_memory", "that model is too big for the memory of this Mac") }
