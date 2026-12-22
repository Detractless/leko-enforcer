//! AppKit glue for the pill window: the non-activating panel, screens, mouse,
//! focus and event monitors. Every function here runs on the main thread.
//! Rects use global top-left coordinates (y grows down from the primary screen top).

use super::Rect;
use block2::RcBlock;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject, Bool, ClassBuilder, Sel};
use objc2::{class, msg_send, sel, ClassType, MainThreadMarker};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationOptions, NSBackingStoreType, NSColor, NSEvent,
    NSEventMask, NSEventModifierFlags, NSEventType, NSPanel, NSRunningApplication, NSScreen, NSWindowCollectionBehavior,
    NSWindowStyleMask, NSWorkspace,
};
use objc2_foundation::{NSNumber, NSPoint, NSRect, NSSize, NSString};
use objc2_quartz_core::{CALayer, CATransaction};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

static KEY_FOCUS: AtomicBool = AtomicBool::new(false);

/// The panel may take key focus only during keyboard move or while a card is open.
pub fn allow_key_focus(on: bool) { KEY_FOCUS.store(on, Ordering::SeqCst); }

fn panel_class() -> &'static AnyClass {
    static CLASS: OnceLock<&'static AnyClass> = OnceLock::new();
    CLASS.get_or_init(|| {
        extern "C-unwind" fn can_key(_: &AnyObject, _: Sel) -> Bool { Bool::new(KEY_FOCUS.load(Ordering::SeqCst)) }
        extern "C-unwind" fn never(_: &AnyObject, _: Sel) -> Bool { Bool::NO }
        let mut builder = ClassBuilder::new(c"LekoNativePillPanel", NSPanel::class()).expect("register pill panel");
        unsafe {
            builder.add_method(sel!(canBecomeKeyWindow), can_key as extern "C-unwind" fn(_, _) -> _);
            builder.add_method(sel!(canBecomeMainWindow), never as extern "C-unwind" fn(_, _) -> _);
        }
        builder.register()
    })
}

pub struct Panel {
    pub window: Retained<NSPanel>,
    pub root: Retained<CALayer>,
    /// Top-left drawing layer for the pill and card. AppKit keeps the hosted root layer
    /// bottom-up, so everything is drawn in this flipped child instead.
    pub canvas: Retained<CALayer>,
    /// The screen tick, held only while a list moves.
    link: std::cell::Cell<Option<Retained<AnyObject>>>,
}

fn cocoa_rect(rect: Rect, primary_h: f64) -> NSRect {
    NSRect::new(NSPoint::new(rect.0, primary_h - (rect.1 + rect.3)), NSSize::new(rect.2, rect.3))
}

impl Panel {
    /// A borderless, clear, click-through panel that floats over full screen apps.
    pub fn new(_mtm: MainThreadMarker, rect: Rect, primary_h: f64) -> Panel {
        let frame = cocoa_rect(rect, primary_h);
        let window: Retained<NSPanel> = unsafe {
            let alloc: Allocated<NSPanel> = msg_send![panel_class(), alloc];
            msg_send![alloc, initWithContentRect: frame, styleMask: NSWindowStyleMask::NonactivatingPanel,
                backing: NSBackingStoreType::Buffered, defer: false]
        };
        unsafe { window.setReleasedWhenClosed(false) };
        window.setLevel(25);
        window.setOpaque(false);
        window.setBackgroundColor(Some(&NSColor::clearColor()));
        window.setHasShadow(false);
        window.setHidesOnDeactivate(false);
        window.setAcceptsMouseMovedEvents(true);
        window.setIgnoresMouseEvents(true);
        // CanJoinAllSpaces | Stationary | IgnoresCycle | FullScreenAuxiliary
        window.setCollectionBehavior(NSWindowCollectionBehavior(337));
        let root = CALayer::new();
        super::pill_layers::named(&root, "root");
        root.setFrame(NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(rect.2, rect.3)).into());
        if let Some(view) = window.contentView() {
            view.setLayer(Some(&root));
            view.setWantsLayer(true);
        }
        let canvas = super::pill_layers::canvas(&root, rect.2, rect.3);
        Panel { window, root, canvas, link: Default::default() }
    }

    /// Starts a layout step in which no layer animates on its own. The window frame, the
    /// pill anchor and the card are then applied together by `end_layout`.
    pub fn begin_layout(&self) {
        CATransaction::begin();
        CATransaction::setDisableActions(true);
    }

    /// Ends the layout step. After a window frame change the layers are pushed out at once,
    /// so no frame is drawn with the new window size and the old layer positions.
    pub fn end_layout(&self, moved: bool) {
        CATransaction::commit();
        if moved { CATransaction::flush(); }
    }

    /// Moves and resizes the window. Call it inside a layout step: the root and canvas then
    /// take the new size at once, where they used to glide there over a quarter second and
    /// carry the pill with them.
    pub fn set_frame(&self, rect: Rect, primary_h: f64) {
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        self.window.setFrame_display(cocoa_rect(rect, primary_h), true);
        let size = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(rect.2, rect.3)).into();
        self.root.setFrame(size);
        self.canvas.setFrame(size);
        CATransaction::commit();
    }

    /// Queues a real mouse event at a global top-left point, for the debug test hooks.
    pub fn post_mouse(&self, mtm: MainThreadMarker, kind: NSEventType, p: (f64, f64), primary_h: f64) {
        let frame = self.window.frame();
        let local = NSPoint::new(p.0 - frame.origin.x, primary_h - p.1 - frame.origin.y);
        let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            kind, local, NSEventModifierFlags(0), 0.0, self.window.windowNumber(), None, 0, 1, 1.0);
        if let Some(event) = event { NSApplication::sharedApplication(mtm).postEvent_atStart(&event, false); }
    }

    pub fn set_ignores_mouse(&self, ignore: bool) { self.window.setIgnoresMouseEvents(ignore); }

    pub fn scale(&self) -> f64 { self.window.backingScaleFactor() }

    pub fn show(&self) { self.window.orderFrontRegardless(); }

    /// Brings the panel forward with key focus, for keyboard move.
    pub fn focus(&self, mtm: MainThreadMarker) {
        #[allow(deprecated)]
        NSApplication::sharedApplication(mtm).activateIgnoringOtherApps(true);
        self.window.makeKeyAndOrderFront(None);
    }

    pub fn resign(&self) { if self.window.isKeyWindow() { self.window.resignKeyWindow(); } }

    /// Runs the screen's own tick only while a list moves: `on_frame` is then called once just
    /// before each picture this window's screen shows. Returns whether the tick is on; it
    /// stays off before macOS 14, where the timer moves the list.
    pub fn sync_frames(&self, moving: bool, on_frame: fn(f64)) -> bool {
        let mut link = self.link.take();
        if moving && link.is_none() { link = self.frame_link(on_frame); }
        if !moving { if let Some(old) = link.take() { unsafe { let _: () = msg_send![&*old, invalidate]; } } }
        let on = link.is_some();
        self.link.set(link);
        on
    }

    fn frame_link(&self, on_frame: fn(f64)) -> Option<Retained<AnyObject>> {
        let view = self.window.contentView()?;
        let _ = ON_FRAME.set(on_frame);
        unsafe {
            let able: bool = msg_send![&*view, respondsToSelector: sel!(displayLinkWithTarget:selector:)];
            if !able { return None; }
            let target: Retained<AnyObject> = msg_send![tick_class(), new];
            let link: Option<Retained<AnyObject>> = msg_send![&*view, displayLinkWithTarget: &*target, selector: sel!(tick:)];
            let main: Retained<AnyObject> = msg_send![class!(NSRunLoop), mainRunLoop];
            // The system's own constant: a look-alike string names a mode that never runs.
            let _: () = msg_send![link.as_deref()?, addToRunLoop: &*main, forMode: kCFRunLoopCommonModes];
            link
        }
    }
}

#[link(name = "QuartzCore", kind = "framework")]
#[allow(non_upper_case_globals)]
extern "C" {
    fn CACurrentMediaTime() -> f64;
    static kCFRunLoopCommonModes: &'static NSString;
}

static ON_FRAME: OnceLock<fn(f64)> = OnceLock::new();

fn tick_class() -> &'static AnyClass {
    static CLASS: OnceLock<&'static AnyClass> = OnceLock::new();
    CLASS.get_or_init(|| {
        extern "C-unwind" fn tick(_: &AnyObject, _: Sel, link: &AnyObject) {
            // How far ahead of now the picture being prepared reaches the screen, in ms.
            let shown: f64 = unsafe { msg_send![link, targetTimestamp] };
            let lead = ((shown - unsafe { CACurrentMediaTime() }) * 1000.0).clamp(0.0, 34.0);
            if let Some(on_frame) = ON_FRAME.get() { on_frame(lead); }
        }
        let mut builder = ClassBuilder::new(c"LekoFrameTick", class!(NSObject)).expect("register frame tick");
        unsafe { builder.add_method(sel!(tick:), tick as extern "C-unwind" fn(_, _, _)); }
        builder.register()
    })
}

/// Every screen in global top-left coordinates, primary first, plus the primary height.
pub fn screens(mtm: MainThreadMarker) -> (Vec<Rect>, f64) {
    let all = NSScreen::screens(mtm);
    let frames: Vec<NSRect> = all.iter().map(|s| s.frame()).collect();
    let primary_h = frames.first().map_or(900.0, |f| f.size.height);
    let rects = frames.iter()
        .map(|f| (f.origin.x, primary_h - (f.origin.y + f.size.height), f.size.width, f.size.height))
        .collect();
    (rects, primary_h)
}

/// The visible part of every screen (no menu bar or Dock), in global top-left coordinates.
pub fn visible_screens(mtm: MainThreadMarker, primary_h: f64) -> Vec<Rect> {
    NSScreen::screens(mtm).iter().map(|s| s.visibleFrame())
        .map(|f| (f.origin.x, primary_h - (f.origin.y + f.size.height), f.size.width, f.size.height)).collect()
}

pub fn mouse_location(primary_h: f64) -> (f64, f64) {
    let p = NSEvent::mouseLocation();
    (p.x, primary_h - p.y)
}

/// Where a mouse event happened, in global top-left coordinates. Local events carry
/// their window; global monitor events are already in screen coordinates.
pub fn event_point(mtm: MainThreadMarker, event: &NSEvent, primary_h: f64) -> (f64, f64) {
    let p = event.locationInWindow();
    let p = match event.window(mtm) { Some(w) => w.convertPointToScreen(p), None => p };
    (p.x, primary_h - p.y)
}

static HAND: AtomicBool = AtomicBool::new(false);

/// True while the pill last asked for the pointing hand.
pub fn hand_shown() -> bool { HAND.load(Ordering::SeqCst) }

/// The pill is never the active app, and the window server lets only the active app set
/// the cursor unless a connection asks for more. The two calls are looked up by name at
/// run time, so a system without them simply keeps the arrow.
fn allow_cursor_in_background() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| unsafe {
        let find = |name: &std::ffi::CStr| libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr());
        let (main, set) = (find(c"CGSMainConnectionID"), find(c"CGSSetConnectionProperty"));
        if main.is_null() || set.is_null() { return; }
        let main: extern "C" fn() -> i32 = std::mem::transmute(main);
        let set: extern "C" fn(i32, i32, *const NSString, *const NSNumber) -> i32 = std::mem::transmute(set);
        let id = main();
        set(id, id, &*NSString::from_str("SetsCursorInBackground"), &*NSNumber::new_bool(true));
    });
}

/// Shows the pointing hand while `on` (the pointer at `at` is over the pill capsule or the
/// card's close X) and gives the arrow back once when it leaves. A test pill follows a
/// made-up pointer, so the real cursor is touched only when it really is at `at`.
pub fn point_hand(on: bool, at: (f64, f64), primary_h: f64) {
    if !HAND.swap(on, Ordering::SeqCst) && !on { return; }
    let real = mouse_location(primary_h);
    if (real.0 - at.0).abs() > 2.0 || (real.1 - at.1).abs() > 2.0 { return; }
    allow_cursor_in_background();
    unsafe {
        let cursor: Retained<AnyObject> = if on { msg_send![class!(NSCursor), pointingHandCursor] } else { msg_send![class!(NSCursor), arrowCursor] };
        let _: () = msg_send![&*cursor, set];
    }
}

pub fn left_button_down() -> bool { NSEvent::pressedMouseButtons() & 1 != 0 }

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGEventSourceKeyState(state: i32, key: u16) -> bool;
}

/// Real state of a key from the HID system, used by the hold watchdog.
pub fn key_down(code: u16) -> bool { unsafe { CGEventSourceKeyState(1, code) } }

pub fn frontmost_pid() -> i32 {
    NSWorkspace::sharedWorkspace().frontmostApplication().map_or(0, |a| a.processIdentifier())
}

pub fn restore_previous_app(pid: i32) {
    if pid <= 0 || pid == std::process::id() as i32 { return; }
    if let Some(app) = NSRunningApplication::runningApplicationWithProcessIdentifier(pid) {
        #[allow(deprecated)]
        app.activateWithOptions(NSApplicationActivationOptions(1));
    }
}

/// A hidden main menu with the Edit items, so Cmd+Z, Shift+Cmd+Z, X, C, V and A reach the text
/// box. The pill shows no menu bar, but AppKit still looks up key equivalents here.
pub fn install_edit_menu(app: &NSApplication) {
    let menu = |title: &str| -> Retained<AnyObject> {
        let title = NSString::from_str(title);
        unsafe { let alloc: Allocated<AnyObject> = msg_send![class!(NSMenu), alloc]; msg_send![alloc, initWithTitle: &*title] }
    };
    let edit = menu("Edit");
    let items = [("Undo", sel!(undo:), "z"), ("Redo", sel!(redo:), "Z"), ("Cut", sel!(cut:), "x"),
        ("Copy", sel!(copy:), "c"), ("Paste", sel!(paste:), "v"), ("Select All", sel!(selectAll:), "a")];
    for (title, action, key) in items {
        let (title, key) = (NSString::from_str(title), NSString::from_str(key));
        unsafe {
            let alloc: Allocated<AnyObject> = msg_send![class!(NSMenuItem), alloc];
            let item: Retained<AnyObject> = msg_send![alloc, initWithTitle: &*title, action: action, keyEquivalent: &*key];
            let _: () = msg_send![&*edit, addItem: &*item];
        }
    }
    let bar = menu("");
    unsafe {
        let holder: Retained<AnyObject> = msg_send![class!(NSMenuItem), new];
        let _: () = msg_send![&*holder, setSubmenu: &*edit];
        let _: () = msg_send![&*bar, addItem: &*holder];
        let _: () = msg_send![app, setMainMenu: &*bar];
    }
}

/// Mouse events the pill listens to while it is not under the cursor.
pub const GLOBAL_EVENTS: NSEventMask = NSEventMask(
    NSEventMask::MouseMoved.0 | NSEventMask::LeftMouseUp.0 | NSEventMask::LeftMouseDragged.0,
);

/// The pill's own windows hear every mouse event, including the button going down.
const OWN_EVENTS: NSEventMask = NSEventMask(GLOBAL_EVENTS.0 | NSEventMask::LeftMouseDown.0);

/// Events delivered to the pill's own window.
pub const LOCAL_EVENTS: NSEventMask = NSEventMask(
    OWN_EVENTS.0 | NSEventMask::ScrollWheel.0 | NSEventMask::KeyDown.0 | NSEventMask::RightMouseDown.0,
);

/// Installs both monitors. `local` returns true to swallow the event.
pub fn install_monitors(
    global: impl Fn(&NSEvent) + 'static,
    local: impl Fn(&NSEvent) -> bool + 'static,
) -> Vec<Retained<AnyObject>> {
    let global_block = RcBlock::new(move |event: NonNull<NSEvent>| global(unsafe { event.as_ref() }));
    let local_block = RcBlock::new(move |event: NonNull<NSEvent>| -> *mut NSEvent {
        if local(unsafe { event.as_ref() }) { std::ptr::null_mut() } else { event.as_ptr() }
    });
    let mut monitors = Vec::new();
    monitors.extend(NSEvent::addGlobalMonitorForEventsMatchingMask_handler(GLOBAL_EVENTS, &global_block));
    monitors.extend(unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(LOCAL_EVENTS, &local_block) });
    monitors
}

/// Watches button presses in other apps. It exists only while a list is open, to fold it,
/// so a resting pill and an open card have no listener for them.
pub fn add_outside_click_monitor(handler: impl Fn(&NSEvent) + 'static) -> Option<Retained<AnyObject>> {
    let block = RcBlock::new(move |event: NonNull<NSEvent>| handler(unsafe { event.as_ref() }));
    NSEvent::addGlobalMonitorForEventsMatchingMask_handler(NSEventMask::LeftMouseDown, &block)
}

pub fn remove_monitor(monitor: &AnyObject) { unsafe { NSEvent::removeMonitor(monitor) }; }
