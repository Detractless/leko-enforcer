//! The term tooltip: its own tiny click-through panel, made on the first hover and freed when
//! the thread closes. It never takes a click, a key or focus, and the pill panel keeps its size
//! and place. Colours come only from the gray palette.

use super::underlines::fits;
use crate::native::palette::Palette;
use crate::native::pill_layers::{canvas, cg, measure, named, rect, set_text, text_layer};
use crate::native::Rect;
use objc2::rc::{Allocated, Retained};
use objc2::{msg_send, ClassType};
use objc2_app_kit::{NSBackingStoreType, NSColor, NSFont, NSPanel, NSWindowCollectionBehavior, NSWindowStyleMask};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use objc2_quartz_core::{CALayer, CATextLayer, CATransaction};

/// The tooltip text size, in points.
pub const FONT_PT: f64 = 11.5;
/// The widest the tooltip may be, border included.
pub const MAX_W: f64 = 240.0;
/// Inner padding: top and bottom, left and right.
const PAD: (f64, f64) = (6.0, 8.0);
/// Gap between the term and the tooltip, and the margin kept from the screen edge.
const GAP: f64 = 6.0;
const MARGIN: f64 = 4.0;

pub struct Tooltip {
    window: Retained<NSPanel>,
    root: Retained<CALayer>,
    canvas: Retained<CALayer>,
    back: Retained<CALayer>,
    text: Retained<CATextLayer>,
    font: Retained<NSFont>,
    frame: Rect,
    text_frame: Rect,
    said: String,
    pub shown: bool,
}

fn cocoa(r: Rect, primary_h: f64) -> NSRect {
    NSRect::new(NSPoint::new(r.0, primary_h - (r.1 + r.3)), NSSize::new(r.2, r.3))
}

/// Where a tooltip of size `w` x `h` goes for a term at `near`: centred under it, above it
/// when there is no room below, and always fully inside `screen`.
pub fn place(near: Rect, w: f64, h: f64, screen: Rect) -> Rect {
    let (left, right) = (screen.0 + MARGIN, screen.0 + screen.2 - MARGIN - w);
    let (top, bottom) = (screen.1 + MARGIN, screen.1 + screen.3 - MARGIN - h);
    let x = (near.0 + near.2 / 2.0 - w / 2.0).min(right).max(left);
    let below = near.1 + near.3 + GAP;
    let y = if below <= bottom { below } else { near.1 - GAP - h };
    (x.round(), y.min(bottom).max(top).round(), w, h)
}

impl Tooltip {
    pub fn new(scale: f64) -> Tooltip {
        let frame = (0.0, 0.0, MAX_W, 40.0);
        let window: Retained<NSPanel> = unsafe {
            let alloc: Allocated<NSPanel> = msg_send![NSPanel::class(), alloc];
            msg_send![alloc, initWithContentRect: cocoa(frame, 900.0), styleMask: NSWindowStyleMask::NonactivatingPanel,
                backing: NSBackingStoreType::Buffered, defer: false]
        };
        unsafe { window.setReleasedWhenClosed(false) };
        window.setLevel(26);
        window.setOpaque(false);
        window.setBackgroundColor(Some(&NSColor::clearColor()));
        window.setHasShadow(false);
        window.setHidesOnDeactivate(false);
        window.setIgnoresMouseEvents(true);
        window.setBecomesKeyOnlyIfNeeded(true);
        // CanJoinAllSpaces | Stationary | IgnoresCycle | FullScreenAuxiliary, as the pill.
        window.setCollectionBehavior(NSWindowCollectionBehavior(337));
        let root = CALayer::new();
        named(&root, "tooltip-root");
        root.setFrame(rect(0.0, 0.0, frame.2, frame.3));
        if let Some(view) = window.contentView() {
            view.setLayer(Some(&root));
            view.setWantsLayer(true);
        }
        let canvas = canvas(&root, frame.2, frame.3);
        let back = CALayer::new();
        back.setCornerRadius(8.0);
        back.setBorderWidth(1.0);
        back.setContentsScale(scale);
        named(&back, "tooltip");
        canvas.addSublayer(&back);
        let font = NSFont::systemFontOfSize_weight(FONT_PT, 0.0);
        let text = text_layer(&back, &font, scale);
        named(&text, "tooltip-text");
        Tooltip { window, root, canvas, back, text, font, frame, text_frame: (0.0, 0.0, 0.0, 0.0), said: String::new(), shown: false }
    }

    /// Shows `said` next to `near` (global top-left), inside `screen`.
    pub fn show(&mut self, said: &str, near: Rect, screen: Rect, p: &Palette, primary_h: f64) {
        let inner = MAX_W - 2.0 * PAD.1 - 2.0;
        let (tw, th) = measure(said, &self.font, inner);
        let (w, h) = (tw + 2.0 * PAD.1 + 2.0, th + 2.0 * PAD.0 + 2.0);
        self.frame = place(near, w, h, screen);
        self.text_frame = (PAD.1 + 1.0, PAD.0 + 1.0, tw, th);
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        self.window.setFrame_display(cocoa(self.frame, primary_h), true);
        for l in [&self.root, &self.canvas] { l.setFrame(rect(0.0, 0.0, w, h)); }
        self.back.setFrame(rect(0.0, 0.0, w, h));
        self.back.setBackgroundColor(Some(&cg(p.fill)));
        self.back.setBorderColor(Some(&cg(p.border)));
        set_text(&self.text, said);
        self.text.setForegroundColor(Some(&cg(p.ink)));
        let t = self.text_frame;
        self.text.setFrame(rect(t.0, t.1, t.2, t.3));
        CATransaction::commit();
        self.said = said.to_string();
        self.window.orderFrontRegardless();
        self.shown = true;
    }

    pub fn hide(&mut self) {
        if self.shown { self.window.orderOut(None); }
        self.shown = false;
    }

    /// Takes the panel off screen for good; the caller then drops it.
    pub fn close(mut self) {
        self.hide();
        self.window.close();
    }

    /// The tooltip's own layer tree and size, for the debug pill's pixel check.
    pub fn root(&self) -> (&CALayer, f64, f64) { (&self.root, self.frame.2, self.frame.3) }

    /// The facts a probe checks: frame, text, size, focus and whether every line fits.
    pub fn report(&self) -> serde_json::Value {
        let t = self.text_frame;
        serde_json::json!({
            "shown": self.shown, "frame": self.frame, "text": self.said, "font_pt": self.font.pointSize(),
            "text_frame": t, "fits": fits(&self.said, &self.font, t.2, t.3), "visible": self.window.isVisible(),
            "is_key": self.window.isKeyWindow(), "can_become_key": self.window.canBecomeKeyWindow(),
            "ignores_mouse": self.window.ignoresMouseEvents(), "level": self.window.level(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::place;

    #[test]
    fn the_tooltip_stays_inside_the_screen() {
        let screen = (0.0, 25.0, 1440.0, 875.0);
        assert_eq!(place((100.0, 100.0, 40.0, 16.0), 200.0, 40.0, screen), (20.0, 122.0, 200.0, 40.0));
        assert_eq!(place((1430.0, 100.0, 10.0, 16.0), 200.0, 40.0, screen).0, 1236.0, "right edge");
        assert_eq!(place((0.0, 100.0, 10.0, 16.0), 200.0, 40.0, screen).0, 4.0, "left edge");
        assert_eq!(place((300.0, 880.0, 40.0, 16.0), 200.0, 40.0, screen).1, 834.0, "above at the bottom");
    }
}
