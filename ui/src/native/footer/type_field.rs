//! The one-line text input that replaces the footer's middle cell in type mode. It is built when
//! type mode opens and freed when it ends, so a resting pill holds no field. The class is reached
//! by name at run time, so this adds no AppKit feature and no package. Main thread only.

use crate::native::palette::{Gray, Palette};
use crate::native::pill_layers::slide_in;
use objc2_quartz_core::CALayer;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyObject, Bool};
use objc2::{class, msg_send};
use objc2_app_kit::{NSFont, NSPanel};
use objc2_foundation::{NSPoint, NSRange, NSRect, NSSize, NSString};

#[derive(Default)]
pub struct TypeField {
    field: Option<Retained<AnyObject>>,
    /// The font's line height: the field is this tall, centered in its row.
    line_h: f64,
    /// The palette ink, used for the caret each time the field takes focus.
    ink: Option<Gray>,
}

/// The palette's gray as an AppKit color, so the input uses only palette colors.
fn color(g: Gray) -> Retained<AnyObject> {
    unsafe { msg_send![class!(NSColor), colorWithSRGBRed: g.level, green: g.level, blue: g.level, alpha: g.alpha] }
}

impl TypeField {
    pub fn is_open(&self) -> bool { self.field.is_some() }

    /// The field's height: one line of its font.
    pub fn line_h(&self) -> f64 { self.line_h }

    /// Opens the input over `cell` (x, y, w, h in window top-left points). `enter` is the slide
    /// distance (window y-up points) when the card is entering, so the box slides and fades with it.
    /// Only takes key focus when `auto_focus` is true so a passive card never steals focus.
    pub fn open(&mut self, window: &NSPanel, win_h: f64, cell: (f64, f64, f64, f64), p: &Palette, font_pt: f64, auto_focus: bool, enter: Option<f64>) {
        self.close(window);
        let Some(view) = window.contentView() else { return };
        let font = NSFont::systemFontOfSize_weight(font_pt, 0.0);
        self.line_h = (font.ascender() - font.descender() + font.leading()).ceil();
        self.ink = Some(p.ink);
        let frame = self.frame_for(win_h, cell);
        let field: Retained<AnyObject> = unsafe {
            let alloc: Allocated<AnyObject> = msg_send![class!(NSTextField), alloc];
            msg_send![alloc, initWithFrame: frame]
        };
        let hint = NSString::from_str("Type a message...");
        unsafe {
            let _: () = msg_send![&*field, setBordered: Bool::NO];
            let _: () = msg_send![&*field, setBezeled: Bool::NO];
            let _: () = msg_send![&*field, setDrawsBackground: Bool::NO];
            let _: () = msg_send![&*field, setFocusRingType: 1usize];
            let _: () = msg_send![&*field, setFont: &*font];
            let _: () = msg_send![&*field, setTextColor: &*color(p.ink)];
            let _: () = msg_send![&*field, setPlaceholderString: &*hint];
            let _: () = msg_send![&*view, addSubview: &*field];
            // The window's shared editor draws the caret once a click focuses the field: ink, not blue.
            let editor: Option<Retained<AnyObject>> = msg_send![window, fieldEditor: Bool::YES, forObject: &*field];
            if let Some(editor) = editor {
                let _: () = msg_send![&*editor, setInsertionPointColor: &*color(p.ink)];
                let _: () = msg_send![&*editor, setAllowsUndo: Bool::YES];
            }
            // A layer-backed field can slide and fade with the card, like the card layers do.
            if let Some(rise) = enter {
                let _: () = msg_send![&*field, setWantsLayer: Bool::YES];
                let layer: Option<Retained<CALayer>> = msg_send![&*field, layer];
                if let Some(layer) = layer { slide_in(&layer, rise); }
            }
        }
        self.field = Some(field);
        if auto_focus { self.focus(window); }
    }

    /// The field's frame: one line tall, centered in its row, in window y-up points.
    fn frame_for(&self, win_h: f64, cell: (f64, f64, f64, f64)) -> NSRect {
        let h = if self.line_h > 0.0 { self.line_h.min(cell.3) } else { cell.3 }.max(1.0);
        let top = cell.1 + (cell.3 - h) / 2.0;
        NSRect::new(NSPoint::new(cell.0, win_h - (top + h)), NSSize::new(cell.2.max(1.0), h))
    }

    /// Repositions the open input when the card or chip row moves.
    pub fn set_frame(&self, win_h: f64, cell: (f64, f64, f64, f64)) {
        let Some(field) = &self.field else { return };
        unsafe { let _: () = msg_send![&**field, setFrame: self.frame_for(win_h, cell)]; }
    }

    /// Gives key focus to the open input with the caret after the last letter (macOS would
    /// select everything), and paints the caret in the palette ink.
    pub fn focus(&self, window: &NSPanel) {
        let Some(field) = &self.field else { return };
        unsafe {
            window.makeKeyWindow();
            let _: Bool = msg_send![window, makeFirstResponder: &**field];
            let Some(editor) = self.editor() else { return };
            if let Some(ink) = self.ink { let _: () = msg_send![&*editor, setInsertionPointColor: &*color(ink)]; }
            let value: Retained<NSString> = msg_send![&**field, stringValue];
            let _: () = msg_send![&*editor, setSelectedRange: NSRange::new(value.length(), 0)];
        }
    }

    /// The field's live editor, only while it has focus.
    fn editor(&self) -> Option<Retained<AnyObject>> {
        let field = self.field.as_ref()?;
        unsafe { msg_send![&**field, currentEditor] }
    }

    /// Takes focus off the field, keeping its text, so no caret blinks. False when it had none.
    pub fn blur(&self, window: &NSPanel) -> bool {
        if self.editor().is_none() { return false; }
        unsafe { let _: Bool = msg_send![window, makeFirstResponder: None::<&AnyObject>]; }
        true
    }

    /// Updates the placeholder text (e.g. `"Listening…"` while dictating).
    pub fn set_placeholder(&self, text: &str) {
        let Some(field) = &self.field else { return };
        let hint = NSString::from_str(text);
        unsafe { let _: () = msg_send![&**field, setPlaceholderString: &*hint]; }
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
