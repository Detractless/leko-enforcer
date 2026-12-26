//! The composer's text box: a text view inside a scroll view. It wraps long text, takes new
//! lines (Shift+Return), and shows the thin macOS scroll bar once the box stops growing. It is
//! built when the card shows and freed when it hides. The classes are reached by name at run
//! time, so this adds no AppKit feature and no package. Main thread only.

use super::layout::field_frame;
use crate::native::palette::{Gray, Palette};
use crate::native::rest_pill::grow_layers::fade_in;
use block2::RcBlock;
use core::ptr::NonNull;
use objc2_quartz_core::{CALayer, CATransaction};
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyObject, Bool};
use objc2::{class, msg_send};
use objc2_app_kit::{NSFont, NSPanel};
use objc2_foundation::{NSPoint, NSRange, NSRect, NSSize, NSString};

#[derive(Default)]
pub struct TypeField {
    /// The scroll view that clips the text and shows the scroll bar.
    scroll: Option<Retained<AnyObject>>,
    /// The text view the user types into.
    field: Option<Retained<AnyObject>>,
    font: Option<Retained<NSFont>>,
    /// The font's line height: the box is this tall per shown line.
    line_h: f64,
    /// The palette ink, used for the caret each time the box takes focus.
    ink: Option<Gray>,
    /// The placeholder now shown, so it is rebuilt only when it changes.
    hint: String,
    /// True while the text is past the box's last line and the scroll bar exists.
    overflow: bool,
    /// Called the moment the user's typing changes the text, before the screen draws, so the
    /// box resizes in the same frame as the edit.
    pub on_edit: Option<fn()>,
    /// The text-changed watch, removed when the box closes.
    watch: Option<Retained<AnyObject>>,
    /// Set while the box is put away for the settings look: whether it had key focus then.
    away: Option<bool>,
    /// True for a one-line box (the Browse search): the cell is the room, the line is centered in
    /// it, long text scrolls sideways instead of wrapping and no Mac focus ring is drawn. Set before `open`.
    pub one_line: bool,
}

/// The palette's gray as an AppKit color, so the input uses only palette colors.
fn color(g: Gray) -> Retained<AnyObject> {
    unsafe { msg_send![class!(NSColor), colorWithSRGBRed: g.level, green: g.level, blue: g.level, alpha: g.alpha] }
}

/// True for a dark theme: its ink is light.
fn dark_ink(ink: Gray) -> bool { ink.level > 0.5 }

/// AppKit's line and paragraph separators read as plain new lines.
fn plain_lines(text: &str) -> String { text.replace(['\u{2028}', '\u{2029}', '\r'], "\n") }

/// One line that scrolls sideways: no wrapping, a text view that grows to the right, no Mac focus ring.
fn one_line_look(scroll: &AnyObject, field: &AnyObject, size: NSSize) {
    unsafe {
        let _: () = msg_send![field, setHorizontallyResizable: Bool::YES];
        let _: () = msg_send![field, setVerticallyResizable: Bool::NO];
        let _: () = msg_send![field, setAutoresizingMask: 0usize];
        let _: () = msg_send![field, setMinSize: size];
        let _: () = msg_send![field, setMaxSize: NSSize::new(1.0e7, size.height)];
        for view in [scroll, field] { let _: () = msg_send![view, setFocusRingType: 1usize]; }
        let container: Option<Retained<AnyObject>> = msg_send![field, textContainer];
        if let Some(c) = container {
            let _: () = msg_send![&*c, setWidthTracksTextView: Bool::NO];
            let _: () = msg_send![&*c, setContainerSize: NSSize::new(1.0e7, 1.0e7)];
        }
    }
}

impl TypeField {
    pub fn is_open(&self) -> bool { self.field.is_some() }

    /// The text view the user types into, for the debug pill's reads of its hint and cursor color.
    pub(crate) fn view(&self) -> Option<&AnyObject> { self.field.as_deref() }

    /// One line of the box's font.
    pub fn line_h(&self) -> f64 { self.line_h }

    /// Opens the input over `cell` (x, y, w, h in window top-left points). `enter` is how many seconds
    /// into the grow the bar is when it is entering, so the box fades in with the bar's contents.
    /// Only takes key focus when `auto_focus` is true so a passive card never steals focus.
    pub fn open(&mut self, window: &NSPanel, win_h: f64, cell: (f64, f64, f64, f64), p: &Palette, font_pt: f64, auto_focus: bool, enter: Option<f64>) {
        self.close(window);
        let Some(view) = window.contentView() else { return };
        let font = NSFont::systemFontOfSize_weight(font_pt, 0.0);
        self.line_h = (font.ascender() - font.descender() + font.leading()).ceil();
        self.ink = None;
        let frame = self.frame_for(win_h, cell);
        let (scroll, field): (Retained<AnyObject>, Retained<AnyObject>) = unsafe {
            let alloc: Allocated<AnyObject> = msg_send![class!(NSScrollView), alloc];
            let scroll: Retained<AnyObject> = msg_send![alloc, initWithFrame: frame];
            let alloc: Allocated<AnyObject> = msg_send![class!(NSTextView), alloc];
            let inner = NSRect::new(NSPoint::new(0.0, 0.0), frame.size);
            (scroll, msg_send![alloc, initWithFrame: inner])
        };
        unsafe {
            // The scroll bar is the thin overlay kind and exists only once the text overflows.
            let _: () = msg_send![&*scroll, setHasVerticalScroller: Bool::NO];
            let _: () = msg_send![&*scroll, setHasHorizontalScroller: Bool::NO];
            let _: () = msg_send![&*scroll, setAutohidesScrollers: Bool::YES];
            let _: () = msg_send![&*scroll, setScrollerStyle: 1isize];
            let _: () = msg_send![&*scroll, setBorderType: 0usize];
            let _: () = msg_send![&*scroll, setDrawsBackground: Bool::NO];
            let _: () = msg_send![&*field, setRichText: Bool::NO];
            let _: () = msg_send![&*field, setImportsGraphics: Bool::NO];
            let _: () = msg_send![&*field, setDrawsBackground: Bool::NO];
            let _: () = msg_send![&*field, setFont: &*font];
            let _: () = msg_send![&*field, setAllowsUndo: Bool::YES];
            // Text wraps at the box's width and the view grows down as lines are added.
            let _: () = msg_send![&*field, setVerticallyResizable: Bool::YES];
            let _: () = msg_send![&*field, setHorizontallyResizable: Bool::NO];
            let _: () = msg_send![&*field, setAutoresizingMask: 2usize];
            let _: () = msg_send![&*field, setMaxSize: NSSize::new(1.0e7, 1.0e7)];
            let _: () = msg_send![&*field, setTextContainerInset: NSSize::new(0.0, 0.0)];
            let container: Option<Retained<AnyObject>> = msg_send![&*field, textContainer];
            if let Some(c) = container {
                let _: () = msg_send![&*c, setWidthTracksTextView: Bool::YES];
                let _: () = msg_send![&*c, setLineFragmentPadding: 2.0f64];
            }
            if self.one_line { one_line_look(&scroll, &field, frame.size); }
            let _: () = msg_send![&*scroll, setDocumentView: &*field];
            let _: () = msg_send![&*view, addSubview: &*scroll];
            // No queue: AppKit calls this right inside the edit, before anything is drawn.
            if let Some(edited) = self.on_edit {
                let block = RcBlock::new(move |_note: NonNull<AnyObject>| edited());
                let center: Retained<AnyObject> = msg_send![class!(NSNotificationCenter), defaultCenter];
                let name = NSString::from_str("NSTextDidChangeNotification");
                self.watch = msg_send![&*center, addObserverForName: &*name, object: &*field, queue: None::<&AnyObject>, usingBlock: &*block];
            }
            // A layer-backed box fades in with the bar's contents; `enter` is how far into the grow it is.
            if let Some(at) = enter {
                let _: () = msg_send![&*scroll, setWantsLayer: Bool::YES];
                let layer: Option<Retained<CALayer>> = msg_send![&*scroll, layer];
                if let Some(layer) = layer { fade_in(&layer, at); }
            }
        }
        (self.scroll, self.field, self.font, self.overflow) = (Some(scroll), Some(field), Some(font), false);
        self.set_theme(p);
        self.hint.clear();
        self.set_placeholder("Type a message...");
        if auto_focus { self.focus(window); }
    }

    /// Paints the text and caret in the theme's ink, and gives the box the theme's light or dark
    /// look so its hint, selection and scroll bar match. Does nothing until the theme changes.
    pub fn set_theme(&mut self, p: &Palette) {
        let (Some(scroll), Some(field)) = (&self.scroll, &self.field) else { return };
        if self.ink == Some(p.ink) { return; }
        self.ink = Some(p.ink);
        let name = NSString::from_str(if dark_ink(p.ink) { "NSAppearanceNameDarkAqua" } else { "NSAppearanceNameAqua" });
        unsafe {
            let look: Option<Retained<AnyObject>> = msg_send![class!(NSAppearance), appearanceNamed: &*name];
            if let Some(look) = look { let _: () = msg_send![&**scroll, setAppearance: &*look]; }
            let _: () = msg_send![&**field, setTextColor: &*color(p.ink)];
            let _: () = msg_send![&**field, setInsertionPointColor: &*color(p.ink)];
            let _: () = msg_send![&**field, setNeedsDisplay: Bool::YES];
        }
    }

    /// The box's frame: its typed lines tall, centered in its row, in window y-up points.
    fn frame_for(&self, win_h: f64, cell: (f64, f64, f64, f64)) -> NSRect {
        let (x, top, w, h) = if self.one_line { (cell.0, cell.1 + ((cell.3 - self.line_h) / 2.0).max(0.0), cell.2, self.line_h.min(cell.3)) } else { field_frame(cell, self.line_h) };
        NSRect::new(NSPoint::new(x, win_h - (top + h)), NSSize::new(w.max(1.0), h))
    }

    /// Moves or resizes the open box when the card, chip row or line count changes. After a
    /// resize the caret is kept in view.
    pub fn set_frame(&self, win_h: f64, cell: (f64, f64, f64, f64)) {
        let (Some(scroll), Some(field)) = (&self.scroll, &self.field) else { return };
        let frame = self.frame_for(win_h, cell);
        unsafe {
            let old: NSRect = msg_send![&**scroll, frame];
            if (old.origin.x, old.origin.y, old.size.width, old.size.height) == (frame.origin.x, frame.origin.y, frame.size.width, frame.size.height) { return; }
            let _: () = msg_send![&**scroll, setFrame: frame];
            let caret: NSRange = msg_send![&**field, selectedRange];
            let _: () = msg_send![&**field, scrollRangeToVisible: caret];
        }
    }

    /// Adds the scroll bar once the text is past the box's last line and removes it after.
    /// While the box still grows the text stays at the top, so a new line never scrolls it
    /// (a scroll would flash the overlay scroll bar for a second).
    pub fn set_overflow(&mut self, overflow: bool) {
        let Some(scroll) = &self.scroll else { return };
        unsafe {
            if overflow != self.overflow {
                let _: () = msg_send![&**scroll, setHasVerticalScroller: Bool::new(overflow)];
                self.overflow = overflow;
            }
            if overflow { return; }
            let Some(clip): Option<Retained<AnyObject>> = msg_send![&**scroll, contentView] else { return };
            let seen: NSRect = msg_send![&*clip, bounds];
            if seen.origin.y == 0.0 { return; }
            let _: () = msg_send![&*clip, scrollToPoint: NSPoint::new(0.0, 0.0)];
            let _: () = msg_send![&**scroll, reflectScrolledClipView: &*clip];
        }
    }

    /// How many lines the typed text fills at the box's width, at least 1.
    pub fn line_count(&self) -> usize {
        let Some(field) = &self.field else { return 1 };
        if self.line_h <= 0.0 { return 1; }
        unsafe {
            let manager: Option<Retained<AnyObject>> = msg_send![&**field, layoutManager];
            let container: Option<Retained<AnyObject>> = msg_send![&**field, textContainer];
            let (Some(manager), Some(container)) = (manager, container) else { return 1 };
            let _: () = msg_send![&*manager, ensureLayoutForTextContainer: &*container];
            let used: NSRect = msg_send![&*manager, usedRectForTextContainer: &*container];
            ((used.size.height / self.line_h).round() as usize).max(1)
        }
    }

    /// Gives key focus to the open box with the caret after the last letter, painted in the
    /// palette ink, and scrolled into view.
    pub fn focus(&self, window: &NSPanel) {
        let Some(field) = &self.field else { return };
        unsafe {
            window.makeKeyWindow();
            let _: Bool = msg_send![window, makeFirstResponder: &**field];
            if let Some(ink) = self.ink { let _: () = msg_send![&**field, setInsertionPointColor: &*color(ink)]; }
            let value: Retained<NSString> = msg_send![&**field, string];
            let end = NSRange::new(value.length(), 0);
            let _: () = msg_send![&**field, setSelectedRange: end];
            let _: () = msg_send![&**field, scrollRangeToVisible: end];
        }
    }

    /// Whether the box has key focus in `window`.
    pub fn is_focused(&self, window: &NSPanel) -> bool {
        let Some(field) = &self.field else { return false };
        let first: Option<Retained<AnyObject>> = unsafe { msg_send![window, firstResponder] };
        first.is_some_and(|f| std::ptr::eq(&*f, &**field))
    }

    /// Takes focus off the box, keeping its text, so no caret blinks. False when it had none.
    pub fn blur(&self, window: &NSPanel) -> bool {
        if !self.is_focused(window) { return false; }
        unsafe { let _: Bool = msg_send![window, makeFirstResponder: None::<&AnyObject>]; }
        true
    }

    /// Hides the box for the settings look and takes focus off it; its text stays. True the one
    /// time it goes away, so the window can take the keys for Esc.
    pub fn put_away(&mut self, window: &NSPanel) -> bool {
        let Some(scroll) = &self.scroll else { return false };
        if self.away.is_some() { return false; }
        // Focus is read before hiding: macOS moves the focus off a view by itself when it is hidden.
        self.away = Some(self.blur(window));
        unsafe { let _: () = msg_send![&**scroll, setHidden: Bool::YES]; }
        true
    }

    /// Shows the box again after the settings look, with its focus back when it had it. Gives
    /// `Some(had_focus)` the one time it comes back.
    pub fn bring_back(&mut self, window: &NSPanel) -> Option<bool> {
        let had = self.away.take()?;
        if let Some(scroll) = &self.scroll { unsafe { let _: () = msg_send![&**scroll, setHidden: Bool::NO]; } }
        if had { self.focus(window); }
        Some(had)
    }

    /// Updates the faint hint shown while the box is empty (e.g. `"Listening…"` while dictating).
    pub fn set_placeholder(&mut self, text: &str) {
        let (Some(field), Some(font)) = (&self.field, &self.font) else { return };
        if self.hint == text { return; }
        self.hint = text.to_string();
        unsafe {
            let attrs: Retained<AnyObject> = msg_send![class!(NSMutableDictionary), dictionary];
            let faint: Retained<AnyObject> = msg_send![class!(NSColor), placeholderTextColor];
            let _: () = msg_send![&*attrs, setObject: &**font, forKey: &*NSString::from_str("NSFont")];
            let _: () = msg_send![&*attrs, setObject: &*faint, forKey: &*NSString::from_str("NSColor")];
            let alloc: Allocated<AnyObject> = msg_send![class!(NSAttributedString), alloc];
            let hint: Retained<AnyObject> = msg_send![alloc, initWithString: &*NSString::from_str(text), attributes: &*attrs];
            let _: () = msg_send![&**field, setPlaceholderAttributedString: &*hint];
            let _: () = msg_send![&**field, setNeedsDisplay: Bool::YES];
        }
    }

    /// Shows or hides what the box draws (text, hint and caret) while it keeps taking keys: used
    /// while the typed words belong to an inline search box instead.
    pub fn set_echo(&mut self, shown: bool) {
        let Some(scroll) = &self.scroll else { return };
        let alpha: f64 = if shown { 1.0 } else { 0.0 };
        unsafe { let _: () = msg_send![&**scroll, setAlphaValue: alpha]; }
    }

    /// What is typed so far, with every line break as a plain new line.
    pub fn text(&self) -> String {
        let Some(field) = &self.field else { return String::new() };
        let value: Option<Retained<NSString>> = unsafe { msg_send![&**field, string] };
        value.map(|s| plain_lines(&s.to_string())).unwrap_or_default()
    }

    /// Puts `text` in the box (dictation, clearing after a send, and the debug pill's hook).
    pub fn set_text(&self, text: &str) {
        let Some(field) = &self.field else { return };
        let value = NSString::from_str(text);
        unsafe { let _: () = msg_send![&**field, setString: &*value]; }
    }

    /// Runs one Edit-menu command (`selectAll:`, `copy:`, `cut:`, `paste:`) on the open box.
    pub fn edit(&self, action: objc2::runtime::Sel) {
        let Some(field) = &self.field else { return };
        unsafe { let _: *mut AnyObject = msg_send![&**field, performSelector: action, withObject: None::<&AnyObject>]; }
    }

    /// True when a cursor blinks in the box: focus in a key window, shown, and nothing selected.
    pub fn caret_blinks(&self, window: &NSPanel) -> bool {
        let (Some(scroll), Some(field), true) = (&self.scroll, &self.field, self.is_focused(window)) else { return false };
        let (hidden, range): (Bool, NSRange) = unsafe { (msg_send![&**scroll, isHiddenOrHasHiddenAncestor], msg_send![&**field, selectedRange]) };
        window.isKeyWindow() && !hidden.as_bool() && range.length == 0
    }

    /// Removes and frees the box. Safe to call when it is not open.
    pub fn close(&mut self, window: &NSPanel) {
        let Some(scroll) = self.scroll.take() else { return };
        (self.field, self.away) = (None, None);
        unsafe {
            if let Some(token) = self.watch.take() {
                let center: Retained<AnyObject> = msg_send![class!(NSNotificationCenter), defaultCenter];
                let _: () = msg_send![&*center, removeObserver: &*token];
            }
            let _: Bool = msg_send![window, makeFirstResponder: None::<&AnyObject>];
            // AppKit cross-fades the whole root layer when a view leaves it, unless actions are off.
            (CATransaction::begin(), CATransaction::setDisableActions(true));
            let _: () = msg_send![&*scroll, removeFromSuperview];
            CATransaction::commit();
        }
    }
}

#[cfg(test)]
#[test]
fn appkit_line_breaks_read_as_new_lines() {
    assert_eq!(plain_lines("a\u{2028}b\u{2029}c\rd\ne"), "a\nb\nc\nd\ne");
}

#[cfg(test)]
#[test]
fn the_box_looks_dark_only_in_the_dark_theme() {
    use crate::native::palette::palette;
    assert!(dark_ink(palette("dark").ink), "dark theme: light ink, dark look");
    assert!(!dark_ink(palette("light").ink), "light theme: dark ink, light look");
}
