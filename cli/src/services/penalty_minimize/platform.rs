//! Hides a blocked app without ending it. Every window is minimized through the Accessibility
//! `AXMinimized` attribute, and the app itself is hidden with `NSRunningApplication.hide()`.
//! Nothing here quits, terminates or force-quits a process: a download, a playing track or an
//! unsaved document keeps running.

use crate::services::os_executor::ObservedApp;

/// Minimize every window of `app`, then hide the app. Succeeds when at least one of the two
/// worked, or when the app has no windows to minimize and is already hidden.
pub fn hide_app(app: &ObservedApp) -> Result<(), String> {
    imp::hide_app(app)
}

#[cfg(target_os = "macos")]
mod imp {
    use std::ffi::{c_char, c_void, CStr};

    use leko_platform_macos::objc::{objc_autoreleasePoolPop, objc_autoreleasePoolPush, objc_getClass, objc_msgSend, sel_registerName, Id, Sel};

    use crate::services::os_executor::ObservedApp;

    type CfRef = *const c_void;
    const UTF8: u32 = 0x0800_0100;

    #[link(name = "ApplicationServices", kind = "framework")]
    extern "C" {
        fn AXIsProcessTrusted() -> u8;
        fn AXUIElementCreateApplication(pid: i32) -> CfRef;
        fn AXUIElementCopyAttributeValue(element: CfRef, attribute: CfRef, value: *mut CfRef) -> i32;
        fn AXUIElementSetAttributeValue(element: CfRef, attribute: CfRef, value: CfRef) -> i32;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        static kCFBooleanTrue: CfRef;
        fn CFStringCreateWithCString(allocator: CfRef, text: *const c_char, encoding: u32) -> CfRef;
        fn CFArrayGetCount(array: CfRef) -> isize;
        fn CFArrayGetValueAtIndex(array: CfRef, index: isize) -> CfRef;
        fn CFRelease(value: CfRef);
    }

    #[link(name = "AppKit", kind = "framework")]
    extern "C" {}

    /// Minimize each window of the process. Returns how many windows were asked to minimize.
    fn minimize_windows(pid: i32) -> Result<usize, String> {
        unsafe {
            if AXIsProcessTrusted() == 0 {
                return Err("Leko needs the Accessibility permission to minimize windows.".to_string());
            }
            let application = AXUIElementCreateApplication(pid);
            if application.is_null() {
                return Err("The app could not be reached through Accessibility.".to_string());
            }
            let windows_key = CFStringCreateWithCString(std::ptr::null(), b"AXWindows\0".as_ptr().cast(), UTF8);
            let minimized_key = CFStringCreateWithCString(std::ptr::null(), b"AXMinimized\0".as_ptr().cast(), UTF8);
            let mut windows: CfRef = std::ptr::null();
            let status = AXUIElementCopyAttributeValue(application, windows_key, &mut windows);
            let mut done = 0usize;
            if status == 0 && !windows.is_null() {
                for index in 0..CFArrayGetCount(windows) {
                    let window = CFArrayGetValueAtIndex(windows, index);
                    if !window.is_null() && AXUIElementSetAttributeValue(window, minimized_key, kCFBooleanTrue) == 0 {
                        done += 1;
                    }
                }
                CFRelease(windows);
            }
            CFRelease(minimized_key);
            CFRelease(windows_key);
            CFRelease(application);
            if status != 0 {
                return Err(format!("The window list could not be read (Accessibility code {status})."));
            }
            Ok(done)
        }
    }

    unsafe fn selector(name: &'static [u8]) -> Sel {
        sel_registerName(name.as_ptr().cast())
    }

    unsafe fn bundle_of(app: Id) -> Option<String> {
        let call: unsafe extern "C" fn(Id, Sel) -> Id = std::mem::transmute(objc_msgSend as *const ());
        let text = call(app, selector(b"bundleIdentifier\0"));
        if text.is_null() {
            return None;
        }
        let bytes = call(text, selector(b"UTF8String\0")) as *const c_char;
        if bytes.is_null() {
            return None;
        }
        Some(CStr::from_ptr(bytes).to_string_lossy().into_owned())
    }

    /// `NSRunningApplication.hide()` after checking the pid still belongs to the same bundle.
    fn hide_with_appkit(app: &ObservedApp) -> Result<(), String> {
        unsafe {
            let pool = objc_autoreleasePoolPush();
            let lookup: unsafe extern "C" fn(Id, Sel, i32) -> Id = std::mem::transmute(objc_msgSend as *const ());
            let running = lookup(objc_getClass(b"NSRunningApplication\0".as_ptr().cast()), selector(b"runningApplicationWithProcessIdentifier:\0"), app.pid);
            let result = if running.is_null() || bundle_of(running) != app.bundle {
                Err("The app exited or its identity changed.".to_string())
            } else {
                let hide: unsafe extern "C" fn(Id, Sel) -> i8 = std::mem::transmute(objc_msgSend as *const ());
                if hide(running, selector(b"hide\0")) != 0 { Ok(()) } else { Err("macOS did not hide the app.".to_string()) }
            };
            objc_autoreleasePoolPop(pool);
            result
        }
    }

    pub fn hide_app(app: &ObservedApp) -> Result<(), String> {
        let minimized = minimize_windows(app.pid);
        let hidden = hide_with_appkit(app);
        match (minimized, hidden) {
            (Ok(_), _) | (_, Ok(())) => Ok(()),
            (Err(first), Err(second)) => Err(format!("{first} {second}")),
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use crate::services::os_executor::ObservedApp;

    pub fn hide_app(_: &ObservedApp) -> Result<(), String> {
        Err("Hiding apps requires macOS.".to_string())
    }
}
