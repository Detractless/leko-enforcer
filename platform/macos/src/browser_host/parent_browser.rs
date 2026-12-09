//! Find the browser that launched the host by walking the parent process chain.

use leko_core::enforcement::browser_guard::fold_to_browser;

const MAX_STEPS: usize = 16;

/// What the probe knows about one process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcInfo {
    pub ppid: i32,
    pub bundle_id: Option<String>,
}

/// Walk from `start_pid` up the parent chain and return the main bundle id of the first known
/// browser (a helper folds into its main app). Stops at pid 1, an unknown pid, or 16 steps.
pub fn find_browser(start_pid: i32, lookup: &dyn Fn(i32) -> Option<ProcInfo>) -> Option<String> {
    let mut pid = start_pid;
    for _ in 0..MAX_STEPS {
        if pid <= 1 {
            return None;
        }
        let info = lookup(pid)?;
        if let Some(browser) = info.bundle_id.as_deref().and_then(fold_to_browser) {
            return Some(browser.bundle_id.to_string());
        }
        if info.ppid == pid {
            return None;
        }
        pid = info.ppid;
    }
    None
}

/// The browser that started this process, from the real process table.
pub fn find_parent_browser() -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        let start = unsafe { getppid() };
        find_browser(start, &system::probe)
    }
    #[cfg(not(target_os = "macos"))]
    {
        None
    }
}

#[cfg(target_os = "macos")]
extern "C" {
    fn getppid() -> i32;
}

#[cfg(target_os = "macos")]
mod system {
    use super::ProcInfo;
    use crate::objc::{objc_autoreleasePoolPop, objc_autoreleasePoolPush, objc_getClass, objc_msgSend, sel_registerName, Id, Sel};
    use std::ffi::{c_char, c_int, c_void, CStr, CString};

    #[link(name = "AppKit", kind = "framework")]
    extern "C" {}
    #[link(name = "Foundation", kind = "framework")]
    extern "C" {}
    extern "C" {
        fn proc_pidinfo(pid: c_int, flavor: c_int, arg: u64, buffer: *mut c_void, size: c_int) -> c_int;
        fn proc_pidpath(pid: c_int, buffer: *mut c_void, size: u32) -> c_int;
    }

    const PROC_PIDTBSDINFO: c_int = 3;
    const BSDINFO_SIZE: usize = 136;
    const BSDINFO_PPID_AT: usize = 16;
    const PATH_MAX_SIZE: usize = 4096;

    unsafe fn sel(name: &'static [u8]) -> Sel {
        sel_registerName(name.as_ptr().cast())
    }
    unsafe fn call0(receiver: Id, name: &'static [u8]) -> Id {
        let f: unsafe extern "C" fn(Id, Sel) -> Id = std::mem::transmute(objc_msgSend as *const ());
        f(receiver, sel(name))
    }
    unsafe fn call_id(receiver: Id, name: &'static [u8], arg: Id) -> Id {
        let f: unsafe extern "C" fn(Id, Sel, Id) -> Id = std::mem::transmute(objc_msgSend as *const ());
        f(receiver, sel(name), arg)
    }
    unsafe fn text(string: Id) -> Option<String> {
        if string.is_null() {
            return None;
        }
        let bytes = call0(string, b"UTF8String\0") as *const c_char;
        if bytes.is_null() {
            return None;
        }
        let value = CStr::from_ptr(bytes).to_string_lossy().into_owned();
        (!value.is_empty()).then_some(value)
    }

    fn parent_pid(pid: i32) -> Option<i32> {
        let mut buffer = [0u8; BSDINFO_SIZE];
        let got = unsafe { proc_pidinfo(pid, PROC_PIDTBSDINFO, 0, buffer.as_mut_ptr().cast(), BSDINFO_SIZE as c_int) };
        if got < (BSDINFO_PPID_AT + 4) as c_int {
            return None;
        }
        let bytes = [buffer[BSDINFO_PPID_AT], buffer[BSDINFO_PPID_AT + 1], buffer[BSDINFO_PPID_AT + 2], buffer[BSDINFO_PPID_AT + 3]];
        Some(u32::from_ne_bytes(bytes) as i32)
    }

    fn executable_path(pid: i32) -> Option<String> {
        let mut buffer = vec![0u8; PATH_MAX_SIZE];
        let got = unsafe { proc_pidpath(pid, buffer.as_mut_ptr().cast(), PATH_MAX_SIZE as u32) };
        if got <= 0 {
            return None;
        }
        buffer.truncate(got as usize);
        String::from_utf8(buffer).ok()
    }

    /// The innermost enclosing `.app` folder of an executable path.
    pub fn enclosing_app(path: &str) -> Option<&str> {
        path.rfind(".app/").map(|at| &path[..at + 4])
    }

    unsafe fn running_app_bundle(pid: i32) -> Option<String> {
        let f: unsafe extern "C" fn(Id, Sel, i32) -> Id = std::mem::transmute(objc_msgSend as *const ());
        let app = f(objc_getClass(b"NSRunningApplication\0".as_ptr().cast()), sel(b"runningApplicationWithProcessIdentifier:\0"), pid);
        if app.is_null() {
            return None;
        }
        text(call0(app, b"bundleIdentifier\0"))
    }

    unsafe fn bundle_at_path(app_path: &str) -> Option<String> {
        let c_path = CString::new(app_path).ok()?;
        let f: unsafe extern "C" fn(Id, Sel, *const c_char) -> Id = std::mem::transmute(objc_msgSend as *const ());
        let string = f(objc_getClass(b"NSString\0".as_ptr().cast()), sel(b"stringWithUTF8String:\0"), c_path.as_ptr());
        if string.is_null() {
            return None;
        }
        let bundle = call_id(objc_getClass(b"NSBundle\0".as_ptr().cast()), b"bundleWithPath:\0", string);
        if bundle.is_null() {
            return None;
        }
        text(call0(bundle, b"bundleIdentifier\0"))
    }

    pub fn probe(pid: i32) -> Option<ProcInfo> {
        let ppid = parent_pid(pid)?;
        let bundle_id = unsafe {
            let pool = objc_autoreleasePoolPush();
            let found = running_app_bundle(pid).or_else(|| {
                let path = executable_path(pid)?;
                bundle_at_path(enclosing_app(&path)?)
            });
            objc_autoreleasePoolPop(pool);
            found
        };
        Some(ProcInfo { ppid, bundle_id })
    }
}
