//! The one-line text input that replaces the footer's middle cell in type mode. It is built when
//! type mode opens and freed when it ends, so a resting pill holds no field. The class is reached
//! by name at run time, so this adds no AppKit feature and no package. Main thread only.

use crate::native::palette::{Gray, Palette};
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyObject, Bool};
use objc2::{class, msg_send};
use objc2_app_kit::{NSFont, NSPanel};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

#[derive(Default)]
pub struct TypeField {
    field: Option<Retained<AnyObject>>,
}

/// The palette's gray as an AppKit color, so the input uses only palette colors.
fn color(g: Gray) -> Retained<AnyObject> {
    unsafe { msg_send![class!(NSColor), colorWithSRGBRed: g.level, green: g.level, blue: g.level, alpha: g.alpha] }
}

impl TypeField {
    pub fn is_open(&self) -> bool { self.field.is_some() }

    /// Opens the input over `cell` (x, y, w, h in window top-left points) and types into it.
    /// The window becomes key without activating the app.
    pub fn open(&mut self, window: &NSPanel, win_h: f64, cell: (f64, f64, f64, f64), p: &Palette, font_pt: f64) {
        self.close(window);
        let Some(view) = window.contentView() else { return };
        let frame = NSRect::new(NSPoint::new(cell.0 + 6.0, win_h - (cell.1 + cell.3) + 6.0), NSSize::new((cell.2 - 12.0).max(1.0), (cell.3 - 12.0).max(1.0)));
        let field: Retained<AnyObject> = unsafe {
            let alloc: Allocated<AnyObject> = msg_send![class!(NSTextField), alloc];
            msg_send![alloc, initWithFrame: frame]
        };
        let font = NSFont::systemFontOfSize_weight(font_pt, 0.0);
        let hint = NSString::from_str("Type your answer");
        unsafe {
            let _: () = msg_send![&*field, setBordered: Bool::NO];
            let _: () = msg_send![&*field, setBezeled: Bool::NO];
            let _: () = msg_send![&*field, setDrawsBackground: Bool::NO];
            let _: () = msg_send![&*field, setFocusRingType: 1usize];
            let _: () = msg_send![&*field, setFont: &*font];
            let _: () = msg_send![&*field, setTextColor: &*color(p.ink)];            let _: () = msg_send![&*field, setPlaceholderString: &*hint];
            let _: () = msg_send![&*view, addSubview: &*field];
            window.makeKeyWindow();
            let _: Bool = msg_send![window, makeFirstResponder: &*field];
        }
        self.field = Some(field);
    }

    /// What is typed so far.
    pub fn text(&self) -> String {
        let Some(field) = &self.field else { return String::new() };
        let value: Option<Retained<NSString>> = unsafe { msg_send![&**field, stringValue] };
        value.map(|s| s.to_string()).unwrap_or_default()
    }

    /// Test hook (debug pill only): puts `text` in the input as if it were typed.
    pub fn set_text(&self, text: &str) {
        let Some(field) = &self.field else { return };
        let value = NSString::from_str(text);
        unsafe { let _: () = msg_send![&**field, setStringValue: &*value]; }
    }

    /// Removes and frees the input. Safe to call when it is not open.
    pub fn close(&mut self, window: &NSPanel) {
        let Some(field) = self.field.take() else { return };
        unsafe {
            let _: Bool = msg_send![window, makeFirstResponder: None::<&AnyObject>];
            let _: () = msg_send![&*field, removeFromSuperview];
        }
    }
}
