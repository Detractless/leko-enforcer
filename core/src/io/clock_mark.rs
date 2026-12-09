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

/// The boot session id, so a wait started before a reboot falls back to the wall clock.
pub fn boot_id() -> String {
    let name = CString::new("kern.bootsessionuuid").expect("static name");
    let mut buffer = [0u8; 128];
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
    if code != 0 || length == 0 {
        return "unknown-boot".to_string();
    }
    let text = &buffer[..length.min(buffer.len())];
    String::from_utf8_lossy(text).trim_end_matches('\0').to_string()
}

/// The real time for a proof: now in the system zone, uptime and boot id.
pub fn system_proof_now() -> ProofNow {
    ProofNow {
        moment: SystemClock::new(system_zone()).moment(),
        uptime_ms: uptime_ms(),
        boot: boot_id(),
    }
}
