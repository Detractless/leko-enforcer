//! The password box of the Key row: a real Mac secure text field. It shows dots, a click places
//! the cursor, and Mac gives nothing to copy or cut from it. Its words are never printed, logged
//! or put in the debug snapshot (only whether it is open, focused and how long it is); closing
//! it empties it first. The classes are reached by name at run time. Main thread only.

use crate::native::palette::{Gray, Palette};
use block2::RcBlock;
use core::ptr::NonNull;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyObject, Bool};
use objc2::{class, msg_send};
use objc2_app_kit::{NSFont, NSPanel};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

#[derive(Default)]
pub struct KeyBox {
    field: Option<Retained<AnyObject>>,
    /// The text-changed watch, removed when the box closes.
    watch: Option<Retained<AnyObject>>,
    /// The font's line height: the box is this tall, centered in its row.
    line_h: f64,
    ink: Option<Gray>,
    /// Called the moment the user's typing changes the words, before the screen draws.
    pub on_edit: Option<fn()>,
}

fn color(g: Gray) -> Retained<AnyObject> {
    unsafe { msg_send![class!(NSColor), colorWithSRGBRed: g.level, green: g.level, blue: g.level, alpha: g.alpha] }
}

/// The cursor's color in a box whose text is `ink`: the same ink the message bar's box gives its cursor.
pub fn cursor_gray(ink: Gray) -> Gray { ink }

impl KeyBox {
    pub fn is_open(&self) -> bool { self.field.is_some() }

    /// The box itself and, while it is edited, its field editor (which owns the cursor), for the debug pill's reads.
    pub(crate) fn view(&self) -> Option<&AnyObject> { self.field.as_deref() }
    pub(crate) fn editor(&self) -> Option<Retained<AnyObject>> { self.field.as_ref().and_then(|f| unsafe { msg_send![&**f, currentEditor] }) }

    /// The frame for `cell` (x, y, w, h in window top-left points): one line tall, in the cell's middle.
    fn frame_for(&self, win_h: f64, cell: (f64, f64, f64, f64)) -> NSRect {
        let h = self.line_h.min(cell.3);
        NSRect::new(NSPoint::new(cell.0, win_h - (cell.1 + (cell.3 - h) / 2.0 + h)), NSSize::new(cell.2.max(1.0), h))
    }

    /// Opens the box over `cell` and gives it the cursor.
    pub fn open(&mut self, window: &NSPanel, win_h: f64, cell: (f64, f64, f64, f64), p: &Palette, font_pt: f64) {
        self.close(window);
        let Some(view) = window.contentView() else { return };
        let font = NSFont::systemFontOfSize_weight(font_pt, 0.0);
        self.line_h = (font.ascender() - font.descender() + font.leading()).ceil();
        let frame = self.frame_for(win_h, cell);
        let field: Retained<AnyObject> = unsafe {
            let alloc: Allocated<AnyObject> = msg_send![class!(NSSecureTextField), alloc];
            msg_send![alloc, initWithFrame: frame]
        };
        unsafe {
            let _: () = msg_send![&*field, setBordered: Bool::NO];
            let _: () = msg_send![&*field, setBezeled: Bool::NO];
            let _: () = msg_send![&*field, setDrawsBackground: Bool::NO];
            let _: () = msg_send![&*field, setFocusRingType: 1usize];
            let _: () = msg_send![&*field, setFont: &*font];
            let _: () = msg_send![&*field, setEditable: Bool::YES];
            let cell_obj: Option<Retained<AnyObject>> = msg_send![&*field, cell];
            if let Some(c) = cell_obj {
                let _: () = msg_send![&*c, setScrollable: Bool::YES];
                let _: () = msg_send![&*c, setUsesSingleLineMode: Bool::YES];
            }
            let _: () = msg_send![&*view, addSubview: &*field];
            if let Some(edited) = self.on_edit {
                let block = RcBlock::new(move |_note: NonNull<AnyObject>| edited());
                let center: Retained<AnyObject> = msg_send![class!(NSNotificationCenter), defaultCenter];
                let name = NSString::from_str("NSControlTextDidChangeNotification");
                self.watch = msg_send![&*center, addObserverForName: &*name, object: &*field, queue: None::<&AnyObject>, usingBlock: &*block];
            }
        }
        (self.field, self.ink) = (Some(field), None);
        self.set_theme(p);
        self.focus(window);
    }

    /// Paints the dots in the theme's ink and gives the box the theme's light or dark look.
    pub fn set_theme(&mut self, p: &Palette) {
        let Some(field) = &self.field else { return };
        // The cursor is painted at every sync: a field editor made after a click starts with the Mac's blue.
        if self.ink == Some(p.ink) { self.paint_cursor(); return; }
        self.ink = Some(p.ink);
        let name = NSString::from_str(if p.ink.level > 0.5 { "NSAppearanceNameDarkAqua" } else { "NSAppearanceNameAqua" });
        unsafe {
            let look: Option<Retained<AnyObject>> = msg_send![class!(NSAppearance), appearanceNamed: &*name];
            if let Some(look) = look { let _: () = msg_send![&**field, setAppearance: &*look]; }
            let _: () = msg_send![&**field, setTextColor: &*color(p.ink)];
        }
        self.paint_cursor();
    }

    /// Gives the cursor the theme's ink, like every other text box. A secure field has no insertion
    /// point of its own: the cursor belongs to its field editor, which exists only while the box is edited.
    fn paint_cursor(&self) {
        let (Some(field), Some(ink)) = (&self.field, self.ink) else { return };
        unsafe {
            let editor: Option<Retained<AnyObject>> = msg_send![&**field, currentEditor];
            if let Some(editor) = editor { let _: () = msg_send![&*editor, setInsertionPointColor: &*color(cursor_gray(ink))]; }
        }
    }

    /// Moves the open box with its row.
    pub fn set_frame(&self, win_h: f64, cell: (f64, f64, f64, f64)) {
        let Some(field) = &self.field else { return };
        let frame = self.frame_for(win_h, cell);
        unsafe {
            let old: NSRect = msg_send![&**field, frame];
            if (old.origin.x, old.origin.y, old.size.width, old.size.height) != (frame.origin.x, frame.origin.y, frame.size.width, frame.size.height) {
                let _: () = msg_send![&**field, setFrame: frame];
            }
        }
    }

    /// The faint words shown while the box is empty, in the same grey and font as the other boxes' hint.
    pub fn set_placeholder(&self, text: &str) {
        let Some(field) = &self.field else { return };
        unsafe {
            let font: Option<Retained<AnyObject>> = msg_send![&**field, font];
            let attrs: Retained<AnyObject> = msg_send![class!(NSMutableDictionary), dictionary];
            let faint: Retained<AnyObject> = msg_send![class!(NSColor), placeholderTextColor];
            if let Some(font) = font { let _: () = msg_send![&*attrs, setObject: &*font, forKey: &*NSString::from_str("NSFont")]; }
            let _: () = msg_send![&*attrs, setObject: &*faint, forKey: &*NSString::from_str("NSColor")];
            let alloc: Allocated<AnyObject> = msg_send![class!(NSAttributedString), alloc];
            let hint: Retained<AnyObject> = msg_send![alloc, initWithString: &*NSString::from_str(text), attributes: &*attrs];
            let _: () = msg_send![&**field, setPlaceholderAttributedString: &*hint];
        }
    }

    /// Gives the box the keys, with the cursor at the end.
    pub fn focus(&self, window: &NSPanel) {
        let Some(field) = &self.field else { return };
        unsafe {
            window.makeKeyWindow();
            let _: Bool = msg_send![window, makeFirstResponder: &**field];
        }
        self.paint_cursor();
    }

    /// Whether the box has the keys in `window`: while it is edited its text editor is the first responder.
    pub fn is_focused(&self, window: &NSPanel) -> bool {
        let Some(field) = &self.field else { return false };
        let first: Option<Retained<AnyObject>> = unsafe { msg_send![window, firstResponder] };
        let Some(first) = first else { return false };
        if std::ptr::eq(&*first, &**field) { return true; }
        unsafe {
            let editor: Bool = msg_send![&*first, isKindOfClass: class!(NSText)];
            if !editor.as_bool() { return false; }
            let owner: Option<Retained<AnyObject>> = msg_send![&*first, delegate];
            owner.is_some_and(|o| std::ptr::eq(&*o, &**field))
        }
    }

    /// True when the open box really is Mac's password field, the kind that shows dots and gives nothing to copy.
    pub fn is_secure(&self) -> bool {
        self.field.as_ref().is_some_and(|f| unsafe { let yes: Bool = msg_send![&**f, isKindOfClass: class!(NSSecureTextField)]; yes.as_bool() })
    }

    /// Runs one Edit-menu command (`selectAll:`, `copy:`, `cut:`, `paste:`) the way the Edit menu
    /// does: it goes to whatever has the keys, which is this box's own editor while it is open.
    pub fn edit(&self, action: objc2::runtime::Sel) {
        if self.field.is_none() { return; }
        unsafe {
            let app: Retained<AnyObject> = msg_send![class!(NSApplication), sharedApplication];
            let _: Bool = msg_send![&*app, sendAction: action, to: None::<&AnyObject>, from: None::<&AnyObject>];
        }
    }

    /// How many letters the box holds (UTF-16 units); the words themselves are not read.
    pub fn len(&self) -> usize {
        let Some(field) = &self.field else { return 0 };
        let value: Option<Retained<NSString>> = unsafe { msg_send![&**field, stringValue] };
        value.map_or(0, |v| v.length())
    }

    /// The words typed, for the form to keep until it is sent. The caller wipes the copy.
    pub fn text(&self) -> String {
        let Some(field) = &self.field else { return String::new() };
        let value: Option<Retained<NSString>> = unsafe { msg_send![&**field, stringValue] };
        value.map(|s| s.to_string()).unwrap_or_default()
    }

    /// Puts `words` in the box (the form's own, after its limit was kept).
    pub fn set_text(&self, words: &str) {
        let Some(field) = &self.field else { return };
        unsafe { let _: () = msg_send![&**field, setStringValue: &*NSString::from_str(words)]; }
    }

    /// Empties the box, takes the keys off it and removes it. Safe to call when it is not open.
    pub fn close(&mut self, window: &NSPanel) {
        let Some(field) = self.field.take() else { return };
        unsafe {
            let _: () = msg_send![&*field, setStringValue: &*NSString::from_str("")];
            if let Some(token) = self.watch.take() {
                let center: Retained<AnyObject> = msg_send![class!(NSNotificationCenter), defaultCenter];
                let _: () = msg_send![&*center, removeObserver: &*token];
            }
            let _: Bool = msg_send![window, makeFirstResponder: None::<&AnyObject>];
            let _: () = msg_send![&*field, removeFromSuperview];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::palette::{DARK, LIGHT};

    /// What the message bar's box asks for its cursor (`type_field.rs`): the theme's ink, as an sRGB color.
    fn bar_cursor(p: &Palette) -> (f64, f64) { (p.ink.level, p.ink.alpha) }

    #[test]
    fn the_key_box_takes_its_hint_as_a_placeholder_and_the_snapshot_reads_it_back() {
        use crate::native::settings_pages::add_model::form::form_fields::Field;
        let field: Retained<AnyObject> = unsafe { let a: Allocated<AnyObject> = msg_send![class!(NSSecureTextField), alloc]; msg_send![a, init] };
        let key = KeyBox { field: Some(field), ..KeyBox::default() };
        assert_eq!(crate::pill_probes::scroll_bar_facts::box_facts::hint_of(key.view().unwrap()), "", "none before it is given");
        key.set_placeholder(Field::Key.hint());
        assert_eq!(crate::pill_probes::scroll_bar_facts::box_facts::hint_of(key.view().unwrap()), "paste your key");
        assert_eq!(key.text(), "", "the hint is no typed word");
    }

    #[test]
    fn the_key_box_uses_the_same_cursor_color_as_every_other_box() {
        for (look, p) in [("light", &LIGHT), ("dark", &DARK)] {
            let asked = cursor_gray(p.ink);
            assert_eq!((asked.level, asked.alpha), bar_cursor(p), "{look}: the Key box asks for the ink every other box asks for");
            assert_eq!(asked.alpha, 1.0, "{look}: the cursor is solid");
        }
        assert!(cursor_gray(LIGHT.ink).level < 0.5 && cursor_gray(DARK.ink).level > 0.5, "dark on the light look, light on the dark look");
    }
}
