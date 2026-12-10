//! Puts the newest reply on the clipboard. A normal run writes the general pasteboard. A
//! debug pill (`LEKO_PILL_DEBUG=1`) writes a pasteboard of its own so a test never touches
//! the real clipboard. An empty text is never written.

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2::{class, msg_send};
use objc2_foundation::NSString;

const TEXT_TYPE: &str = "public.utf8-plain-text";

fn board() -> Retained<AnyObject> {
    unsafe {
        if std::env::var("LEKO_PILL_DEBUG").as_deref() == Ok("1") {
            let name = NSString::from_str(&format!("leko-pill-debug-{}", std::process::id()));
            msg_send![class!(NSPasteboard), pasteboardWithName: &*name]
        } else {
            msg_send![class!(NSPasteboard), generalPasteboard]
        }
    }
}

/// Replaces the clipboard text. Returns false, and leaves the clipboard alone, for empty text.
pub fn write(text: &str) -> bool {
    if text.trim().is_empty() { return false; }
    let (value, kind) = (NSString::from_str(text), NSString::from_str(TEXT_TYPE));
    unsafe {
        let board = board();
        let _: isize = msg_send![&*board, clearContents];
        let ok: Bool = msg_send![&*board, setString: &*value, forType: &*kind];
        ok.as_bool()
    }
}

/// What the clipboard holds now, for the debug snapshot.
pub fn read() -> Option<String> {
    let kind = NSString::from_str(TEXT_TYPE);
    unsafe {
        let board = board();
        let text: Option<Retained<NSString>> = msg_send![&*board, stringForType: &*kind];
        text.map(|t| t.to_string())
    }
}
