//! The one real Trash step: moves a file or folder to the user's Trash with the call Finder uses,
//! `-[NSFileManager trashItemAtURL:resultingItemURL:error:]`, so "Put Back" works. Nothing is deleted
//! for good. A refused call is an error sentence, never a panic. Callers pass this function in as a
//! value; no test calls it.

use std::path::Path;

#[cfg(target_os = "macos")]
mod platform {
    use crate::objc::{objc_autoreleasePoolPop, objc_autoreleasePoolPush, objc_getClass, objc_msgSend, sel_registerName, Id, Sel};
    use std::ffi::{c_char, CStr, CString};
    use std::path::Path;
    use std::ptr;

    #[link(name = "Foundation", kind = "framework")]
    extern "C" {}

    unsafe fn selector(name: &'static [u8]) -> Sel { sel_registerName(name.as_ptr().cast()) }
    unsafe fn class(name: &'static [u8]) -> Id { objc_getClass(name.as_ptr().cast()) }

    pub fn move_to_trash(path: &Path) -> Result<(), String> {
        let text = path.to_str().ok_or("the folder name cannot be read as text")?;
        let c_path = CString::new(text).map_err(|_| "the folder name is not usable".to_string())?;
        // SAFETY: every call below is a plain Objective-C message with the signature its selector has;
        // all objects live in the autorelease pool that is popped before this returns.
        unsafe {
            let pool = objc_autoreleasePoolPush();
            let result = trash(&c_path);
            objc_autoreleasePoolPop(pool);
            result
        }
    }

    unsafe fn trash(c_path: &CStr) -> Result<(), String> {
        let from_text: unsafe extern "C" fn(Id, Sel, *const c_char) -> Id = std::mem::transmute(objc_msgSend as *const ());
        let ns_path = from_text(class(b"NSString\0"), selector(b"stringWithUTF8String:\0"), c_path.as_ptr());
        if ns_path.is_null() {
            return Err("the folder name could not be made into a system string".into());
        }
        let from_path: unsafe extern "C" fn(Id, Sel, Id) -> Id = std::mem::transmute(objc_msgSend as *const ());
        let url = from_path(class(b"NSURL\0"), selector(b"fileURLWithPath:\0"), ns_path);
        let no_args: unsafe extern "C" fn(Id, Sel) -> Id = std::mem::transmute(objc_msgSend as *const ());
        let manager = no_args(class(b"NSFileManager\0"), selector(b"defaultManager\0"));
        if url.is_null() || manager.is_null() {
            return Err("the system file manager could not be reached".into());
        }
        let mut error: Id = ptr::null_mut();
        let trash_item: unsafe extern "C" fn(Id, Sel, Id, *mut Id, *mut Id) -> i8 = std::mem::transmute(objc_msgSend as *const ());
        let moved = trash_item(manager, selector(b"trashItemAtURL:resultingItemURL:error:\0"), url, ptr::null_mut(), &mut error);
        if moved != 0 {
            return Ok(());
        }
        Err(describe(error).unwrap_or_else(|| "macOS refused to move it to the Trash".into()))
    }

    /// The system's own sentence for a failed call, when it gave one.
    unsafe fn describe(error: Id) -> Option<String> {
        if error.is_null() {
            return None;
        }
        let no_args: unsafe extern "C" fn(Id, Sel) -> Id = std::mem::transmute(objc_msgSend as *const ());
        let text = no_args(error, selector(b"localizedDescription\0"));
        if text.is_null() {
            return None;
        }
        let utf8: unsafe extern "C" fn(Id, Sel) -> *const c_char = std::mem::transmute(objc_msgSend as *const ());
        let raw = utf8(text, selector(b"UTF8String\0"));
        (!raw.is_null()).then(|| CStr::from_ptr(raw).to_string_lossy().into_owned())
    }
}

#[cfg(not(target_os = "macos"))]
mod platform {
    use std::path::Path;
    pub fn move_to_trash(_: &Path) -> Result<(), String> { Err("the Trash needs macOS".into()) }
}

/// Moves `path` to the Trash. The error is one plain sentence.
pub fn move_to_trash(path: &Path) -> Result<(), String> {
    platform::move_to_trash(path)
}
