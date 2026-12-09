//! aarch64 SME (SMOPA) q8 tile. Stub until builder M fills `tile`; `ready` stays false until the
//! sweep shows it beats dotprod.

use super::super::kernel_choice::Q8Kernel;
use super::TileEntry;

pub const ENTRY: TileEntry = TileEntry { kernel: Q8Kernel::Sme, mr: 16, ready: false, detected, tile: None };

/// True when the CPU reports `FEAT_SME`.
#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
pub fn detected() -> bool {
    extern "C" {
        fn sysctlbyname(
            name: *const std::ffi::c_char,
            oldp: *mut std::ffi::c_void,
            oldlenp: *mut usize,
            newp: *mut std::ffi::c_void,
            newlen: usize,
        ) -> std::ffi::c_int;
    }
    let mut value: u32 = 0;
    let mut len = std::mem::size_of::<u32>();
    // SAFETY: a NUL-terminated name and a 4-byte output buffer of the length passed.
    let rc = unsafe {
        sysctlbyname(c"hw.optional.arm.FEAT_SME".as_ptr(), (&mut value as *mut u32).cast(), &mut len, std::ptr::null_mut(), 0)
    };
    rc == 0 && value == 1
}

#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
pub fn detected() -> bool {
    false
}
