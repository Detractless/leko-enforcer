//! The real clocks a proof reads: wall clock, macOS system zone, the uptime clock that keeps
//! counting during sleep, and the boot session id. Tests build `ProofNow` by hand instead.

use std::ffi::CString;

use crate::clock::Clock;
use crate::io::clock::SystemClock;
use chrono_tz::Tz;

use crate::domain::seal_eval::ProofNow;

/// The zone named by the `/etc/localtime` link, or UTC when it cannot be read.
pub fn system_zone() -> Tz {
    std::fs::read_link("/etc/localtime")
        .ok()
        .and_then(|target| {
            let text = target.to_string_lossy().to_string();
            text.split("zoneinfo/").nth(1).map(str::to_string)
        })
        .and_then(|name| name.parse::<Tz>().ok())
        .unwrap_or(Tz::UTC)
}

/// Milliseconds since boot, counting sleep (macOS CLOCK_MONOTONIC is continuous time).
pub fn uptime_ms() -> u64 {
    let mut spec = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: clock_gettime writes into the timespec we own.
    let code = unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut spec) };
    if code != 0 {
        return 0;
    }
    (spec.tv_sec as u64) * 1000 + (spec.tv_nsec as u64) / 1_000_000
}

/// Reads a sysctl value into `buffer`, giving the bytes written, or None when it fails.
fn sysctl_bytes(name: &str, buffer: &mut [u8]) -> Option<usize> {
    let name = CString::new(name).ok()?;
    let mut length: libc::size_t = buffer.len();
    // SAFETY: sysctlbyname writes at most `length` bytes into our buffer.
    let code = unsafe {
        libc::sysctlbyname(
            name.as_ptr(),
            buffer.as_mut_ptr() as *mut libc::c_void,
            &mut length,
            std::ptr::null_mut(),
            0,
        )
    };
    (code == 0 && length > 0).then_some(length.min(buffer.len()))
}

/// `kern.bootsessionuuid`, when it can be read.
fn boot_session() -> Option<String> {
    let mut buffer = [0u8; 128];
    let length = sysctl_bytes("kern.bootsessionuuid", &mut buffer)?;
    let text = String::from_utf8_lossy(&buffer[..length]).trim_end_matches('\0').trim().to_string();
    (!text.is_empty()).then_some(text)
}

/// `kern.boottime` as seconds and microseconds, when it can be read.
fn boot_time() -> Option<(i64, i64)> {
    let mut buffer = [0u8; std::mem::size_of::<libc::timeval>()];
    let length = sysctl_bytes("kern.boottime", &mut buffer)?;
    if length < buffer.len() {
        return None;
    }
    // SAFETY: the buffer holds exactly one timeval written by the kernel.
    let value: libc::timeval = unsafe { std::ptr::read_unaligned(buffer.as_ptr() as *const libc::timeval) };
    (value.tv_sec > 0).then_some((value.tv_sec as i64, value.tv_usec as i64))
}

/// The boot id from the boot session uuid, else from the boot time, else `unknown-boot`.
pub fn boot_id_from(session: Option<String>, boottime: Option<(i64, i64)>) -> String {
    match (session, boottime) {
        (Some(session), _) => session,
        (None, Some((seconds, micros))) => format!("boottime-{seconds}-{micros}"),
        (None, None) => crate::domain::seal_eval::UNKNOWN_BOOT.to_string(),
    }
}

/// The boot id: a countdown started before a reboot falls back to the wall clock, and a
/// restart seal opens only when it changed.
pub fn boot_id() -> String {
    boot_id_from(boot_session(), boot_time())
}

/// The real time for a proof: now in the system zone, uptime and boot id.
pub fn system_proof_now() -> ProofNow {
    ProofNow {
        moment: SystemClock::new(system_zone()).moment(),
        uptime_ms: uptime_ms(),
        boot: boot_id(),
    }
}
