//! Whether the screen is locked, from the macOS login session (`CGSSessionScreenIsLocked`).
//! A Mac that is asleep stops ticking; its first tick afterwards is cut down by the tick cap.

#[cfg(target_os = "macos")]
mod session {
    use std::ffi::{c_char, c_void, CString};

    #[link(name = "ApplicationServices", kind = "framework")]
    extern "C" {
        fn CGSessionCopyCurrentDictionary() -> *const c_void;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFDictionaryGetValue(dict: *const c_void, key: *const c_void) -> *const c_void;
        fn CFStringCreateWithCString(alloc: *const c_void, text: *const c_char, encoding: u32) -> *const c_void;
        fn CFBooleanGetValue(value: *const c_void) -> u8;
        fn CFRelease(object: *const c_void);
    }

    const UTF8: u32 = 0x0800_0100;

    pub fn locked() -> bool {
        let Ok(name) = CString::new("CGSSessionScreenIsLocked") else { return false };
        // SAFETY: every object is checked for null before use, and each object created here is
        // released once. The value is owned by the dictionary and is not released.
        unsafe {
            let dict = CGSessionCopyCurrentDictionary();
            if dict.is_null() {
                return false;
            }
            let key = CFStringCreateWithCString(std::ptr::null(), name.as_ptr(), UTF8);
            let mut result = false;
            if !key.is_null() {
                let value = CFDictionaryGetValue(dict, key);
                result = !value.is_null() && CFBooleanGetValue(value) != 0;
                CFRelease(key);
            }
            CFRelease(dict);
            result
        }
    }
}

/// True while the login screen is up. Anything that cannot be read counts as unlocked.
pub fn screen_is_locked() -> bool {
    #[cfg(target_os = "macos")]
    {
        session::locked()
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}
