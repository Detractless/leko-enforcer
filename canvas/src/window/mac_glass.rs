//! The smoked glass behind the page. The Mac blurs the desktop, a brown tint lies on the blur, and
//! the page lies on the tint. The top strip with the Mac buttons stays free of the page.

use std::cell::Cell;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol};
use objc2::{define_class, msg_send, sel, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameDarkAqua, NSAutoresizingMaskOptions, NSBox, NSBoxType, NSColor, NSTitlePosition,
    NSTitlebarSeparatorStyle, NSVisualEffectBlendingMode, NSVisualEffectMaterial, NSVisualEffectState, NSVisualEffectView, NSWindow,
    NSWindowButton, NSWorkspace, NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification,
};
use serde_json::{json, Value};
use tao::dpi::{LogicalPosition, LogicalSize};
use tao::platform::macos::WindowExtMacOS;
use tao::window::Window;
use wry::Rect;

/// How much of the blurred desktop shows through the window, from 0 (none) to 1 (all).
pub const SEE_THROUGH: f64 = 0.38;
/// The smoked brown of the page, `--bg` in `ui/styles/glass-theme.css`.
const TINT: [u8; 3] = [0x28, 0x1e, 0x18];
/// The height of the strip with the Mac buttons, for the smallest window size.
pub const STRIP: f64 = 28.0;

struct Layers {
    window: Retained<NSWindow>,
    blur: Retained<NSVisualEffectView>,
    tint: Retained<NSBox>,
    /// Stands in for the Mac setting during the self check.
    pretend: Cell<Option<bool>>,
}

impl Layers {
    fn solid(&self) -> bool {
        self.pretend.get().unwrap_or_else(|| NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceTransparency())
    }

    fn paint(&self) {
        let solid = self.solid();
        let [red, green, blue] = TINT.map(|part| f64::from(part) / 255.0);
        let alpha = if solid { 1.0 } else { 1.0 - SEE_THROUGH };
        self.tint.setFillColor(&NSColor::colorWithSRGBRed_green_blue_alpha(red, green, blue, alpha));
        self.blur.setHidden(solid);
    }
}

define_class!(
    // SAFETY: NSObject has no subclassing rules, and this class has no Drop of its own.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "LekoCanvasGlass"]
    #[ivars = Layers]
    struct GlassKeeper;

    impl GlassKeeper {
        #[unsafe(method(displayOptionsChanged:))]
        fn display_options_changed(&self, _note: Option<&AnyObject>) {
            self.ivars().paint();
        }
    }
);

/// Keeps the glass and follows the Mac's "Reduce transparency" setting while the window is open.
pub struct Glass(Retained<GlassKeeper>);

impl Glass {
    /// Lays the blur and the tint into the window. Call it before the web view is added.
    pub fn install(window: &Window) -> Result<Glass, String> {
        let mtm = MainThreadMarker::new().ok_or("The window glass needs the main thread.")?;
        // SAFETY: tao gives the live NSWindow of this window, and this is the main thread.
        let window = unsafe { Retained::retain(window.ns_window().cast::<NSWindow>()) }.ok_or("The Mac gave no window.")?;
        let content = window.contentView().ok_or("The Mac window has no content.")?;
        window.setOpaque(false);
        window.setBackgroundColor(Some(&NSColor::clearColor()));
        window.setTitlebarSeparatorStyle(NSTitlebarSeparatorStyle::None);
        // SAFETY: a constant of AppKit that is there on every supported Mac.
        window.setAppearance(NSAppearance::appearanceNamed(unsafe { NSAppearanceNameDarkAqua }).as_deref());

        let fills = NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable;
        let blur = NSVisualEffectView::initWithFrame(NSVisualEffectView::alloc(mtm), content.bounds());
        // Lets about 60 percent of the desktop through. Most other dark materials stop 80 percent.
        blur.setMaterial(NSVisualEffectMaterial::HUDWindow);
        blur.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
        // Always active, so the glass does not turn grey when another app is in front.
        blur.setState(NSVisualEffectState::Active);
        blur.setAutoresizingMask(fills);
        content.addSubview(&blur);

        let tint = NSBox::initWithFrame(NSBox::alloc(mtm), content.bounds());
        tint.setBoxType(NSBoxType::Custom);
        tint.setTitlePosition(NSTitlePosition::NoTitle);
        tint.setBorderWidth(0.0);
        tint.setAutoresizingMask(fills);
        content.addSubview(&tint);

        let keeper = GlassKeeper::alloc(mtm).set_ivars(Layers { window, blur, tint, pretend: Cell::new(None) });
        // SAFETY: the plain init of NSObject.
        let keeper: Retained<GlassKeeper> = unsafe { msg_send![super(keeper), init] };
        // SAFETY: the keeper answers `displayOptionsChanged:` and lives as long as the window. The
        // center forgets it by itself when it goes away.
        unsafe {
            NSWorkspace::sharedWorkspace().notificationCenter().addObserver_selector_name_object(
                &keeper,
                sel!(displayOptionsChanged:),
                Some(NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification),
                None,
            );
        }
        keeper.ivars().paint();
        Ok(Glass(keeper))
    }

    /// Where the page goes: everything below the strip, or the whole screen in full screen.
    pub fn page_area(&self) -> Rect {
        let window = &self.0.ivars().window;
        let free = window.contentLayoutRect();
        let full = window.contentView().map_or(free.size.height, |content| content.bounds().size.height);
        let top = (full - free.origin.y - free.size.height).max(0.0);
        Rect { position: LogicalPosition::new(free.origin.x, top).into(), size: LogicalSize::new(free.size.width, free.size.height).into() }
    }

    /// For the self check: puts the window on the screen where nobody can see or click it. The Mac
    /// draws no frames for a hidden window, so a hidden one could not test a hold. The page also
    /// keeps its pace when another window or the lock screen covers it.
    pub fn show_unseen(&self, page: &NSObject) {
        let detection = sel!(_setWindowOcclusionDetectionEnabled:);
        if page.respondsToSelector(detection) {
            // SAFETY: the web view has this setter, and it takes one BOOL and gives nothing back.
            unsafe { msg_send![page, _setWindowOcclusionDetectionEnabled: false] }
        }
        let window = &self.0.ivars().window;
        window.setAlphaValue(0.0);
        window.setIgnoresMouseEvents(true);
        window.orderFrontRegardless();
    }

    /// For the self check: acts as if the Mac setting had just been switched, by the Mac's own message.
    pub fn pretend_reduced(&self, reduced: Option<bool>) {
        self.0.ivars().pretend.set(reduced);
        // SAFETY: posts the message with no sender, on the main thread, as the Mac does.
        unsafe {
            NSWorkspace::sharedWorkspace()
                .notificationCenter()
                .postNotificationName_object(NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification, None);
        }
    }

    /// For the self check: what the window is made of right now.
    pub fn facts(&self) -> Value {
        let Layers { window, blur, tint, .. } = self.0.ivars();
        let area = self.page_area();
        let (at, size) = (area.position.to_logical::<f64>(1.0), area.size.to_logical::<f64>(1.0));
        let kinds = [NSWindowButton::CloseButton, NSWindowButton::MiniaturizeButton, NSWindowButton::ZoomButton];
        let buttons = kinds.map(|kind| {
            window.standardWindowButton(kind).map(|button| {
                let place = button.convertRect_toView(button.bounds(), None);
                let high = window.frame().size.height;
                json!({ "shown": !button.isHidden(), "top": high - place.origin.y - place.size.height, "bottom": high - place.origin.y })
            })
        });
        json!({
            "opaque": window.isOpaque(),
            "windowColor": window.backgroundColor().alphaComponent(),
            "blurred": !blur.isHidden() && blur.blendingMode() == NSVisualEffectBlendingMode::BehindWindow,
            "sameShadeUnfocused": blur.state() == NSVisualEffectState::Active,
            "tint": tint.fillColor().alphaComponent(),
            "tintColor": TINT,
            "seeThrough": SEE_THROUGH,
            "pageTop": at.y,
            "pageSize": [size.width, size.height],
            "draggable": window.isMovable(),
            "buttons": buttons,
        })
    }
}
