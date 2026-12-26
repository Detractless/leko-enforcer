//! What the debug pill reports for the on-screen tests of the Browse scroll bar and the add form's
//! boxes: a text box's hint and its cursor color (never its words), and the scroll bar layer's place.
//! Each read is a small function with a fast test, so the window tests only compare what these say.

use crate::native::model_strip::strip_lists::StripLists;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2::{class, msg_send};
use objc2_foundation::NSString;
use objc2_quartz_core::CALayer;
use serde_json::{json, Value};

/// A color as sRGB red, green, blue and alpha, each rounded to three decimals so equal looks read equal.
pub fn rgba_of(color: &AnyObject) -> Option<[f64; 4]> {
    unsafe {
        let space: Retained<AnyObject> = msg_send![class!(NSColorSpace), sRGBColorSpace];
        let srgb: Option<Retained<AnyObject>> = msg_send![color, colorUsingColorSpace: &*space];
        let c = srgb?;
        let parts: [f64; 4] = [msg_send![&*c, redComponent], msg_send![&*c, greenComponent], msg_send![&*c, blueComponent], msg_send![&*c, alphaComponent]];
        Some(parts.map(|v| (v * 1000.0).round() / 1000.0))
    }
}

/// The color of the cursor a text view (or the field editor of a secure field) draws.
pub fn cursor_rgba(view: &AnyObject) -> Option<[f64; 4]> {
    let color: Option<Retained<AnyObject>> = unsafe { msg_send![view, insertionPointColor] };
    let color = color?;
    rgba_of(&color)
}

/// The hint a text view shows while it is empty: its attributed placeholder, else a control's plain one.
/// A box with no hint reads as an empty string.
pub fn hint_of(view: &AnyObject) -> String {
    unsafe {
        let has: Bool = msg_send![view, respondsToSelector: objc2::sel!(placeholderAttributedString)];
        let attributed: Option<Retained<AnyObject>> = if has.as_bool() { msg_send![view, placeholderAttributedString] } else { None };
        let words: Option<Retained<NSString>> = match attributed {
            Some(a) => msg_send![&*a, string],
            None => msg_send![view, placeholderString],
        };
        words.map(|w| w.to_string()).unwrap_or_default()
    }
}

/// One box as the snapshot shows it: its hint and the cursor color, never anything typed in it.
pub fn box_json(hint: Option<String>, cursor: Option<[f64; 4]>) -> Value { json!({ "hint": hint, "cursor": cursor }) }

/// The first layer called `name` at or below `root`.
pub fn find_layer(root: &CALayer, name: &str) -> Option<Retained<CALayer>> {
    let subs = unsafe { root.sublayers() }?;
    for layer in subs.iter() {
        if layer.name().is_some_and(|n| n.to_string() == name) { return Some(layer); }
        if let Some(found) = find_layer(&layer, name) { return Some(found); }
    }
    None
}

/// The Browse list's place and the scroll bar as drawn: the list's offset and most offset (points),
/// and the real layer named `bar_name` (found under `root`): whether it shows and its rectangle.
pub fn scroll_json(lists: &StripLists, root: &CALayer, bar_name: &str) -> Value {
    let bar = find_layer(root, bar_name).map(|l| {
        let f = l.frame();
        json!({ "hidden": l.isHidden(), "x": f.origin.x, "y": f.origin.y, "w": f.size.width, "h": f.size.height })
    });
    json!({ "offset": lists.scroll, "max": lists.max_scroll(), "bar": bar })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::palette::{DARK, LIGHT};
    use crate::native::settings_pages::browse_models::browse_layers::{BrowseLayers, THUMB_NAME};
    use crate::native::settings_pages::page_sizes::body_of;
    use crate::native::thread::corner_menu::CornerMenu;

    fn color(level: f64, alpha: f64) -> Retained<AnyObject> {
        unsafe { msg_send![class!(NSColor), colorWithSRGBRed: level, green: level, blue: level, alpha: alpha] }
    }

    #[test]
    fn a_color_reads_as_four_rounded_numbers_and_the_same_look_reads_the_same() {
        assert_eq!(rgba_of(&color(0.5, 1.0)), Some([0.5, 0.5, 0.5, 1.0]));
        assert_eq!(rgba_of(&color(0.123_456, 0.5)), Some([0.123, 0.123, 0.123, 0.5]));
        for p in [&DARK, &LIGHT] {
            let (a, b) = (rgba_of(&color(p.ink.level, p.ink.alpha)), rgba_of(&color(p.ink.level, p.ink.alpha)));
            assert!(a.is_some() && a == b, "two boxes given the same ink read the same cursor");
        }
        assert_ne!(rgba_of(&color(DARK.ink.level, 1.0)), rgba_of(&color(LIGHT.ink.level, 1.0)), "the two looks read apart");
        // Mac's own blue, the cursor of a box nobody painted, reads apart from every ink.
        let blue: Retained<AnyObject> = unsafe { msg_send![class!(NSColor), colorWithSRGBRed: 0.0f64, green: 0.4f64, blue: 1.0f64, alpha: 1.0f64] };
        assert!([&DARK, &LIGHT].iter().all(|p| rgba_of(&blue) != rgba_of(&color(p.ink.level, p.ink.alpha))));
    }

    #[test]
    fn a_text_view_reads_its_own_hint_and_cursor_color() {
        use objc2::rc::Allocated;
        let view: Retained<AnyObject> = unsafe { let a: Allocated<AnyObject> = msg_send![class!(NSTextView), alloc]; msg_send![a, init] };
        let ink = color(DARK.ink.level, DARK.ink.alpha);
        let set: Retained<AnyObject> = unsafe { let a: Allocated<AnyObject> = msg_send![class!(NSAttributedString), alloc]; msg_send![a, initWithString: &*NSString::from_str("as the service names it")] };
        unsafe {
            let _: () = msg_send![&*view, setInsertionPointColor: &*ink];
            let _: () = msg_send![&*view, setPlaceholderAttributedString: &*set];
        }
        assert_eq!(hint_of(&view), "as the service names it");
        assert_eq!(cursor_rgba(&view), rgba_of(&ink), "the cursor reads as the ink it was given");
        // A field with no hint reads as empty words.
        let empty: Retained<AnyObject> = unsafe { let a: Allocated<AnyObject> = msg_send![class!(NSTextField), alloc]; msg_send![a, init] };
        assert_eq!(hint_of(&empty), "");
    }

    #[test]
    fn a_box_is_reported_by_its_hint_and_cursor_alone() {
        let one = box_json(Some("as the service names it".into()), Some([0.1, 0.2, 0.3, 1.0]));
        assert_eq!(one, json!({ "hint": "as the service names it", "cursor": [0.1, 0.2, 0.3, 1.0] }));
        assert_eq!(box_json(None, None), json!({ "hint": null, "cursor": null }), "a box that is not open reads as null");
        assert_eq!(one.as_object().map(|o| o.len()), Some(2), "nothing typed is ever a field");
    }

    #[test]
    fn the_scroll_report_follows_the_real_bar_layer() {
        let mut menu = CornerMenu::default();
        menu.lists.toggle(crate::native::model_strip::strip_lists::Open::Menu);
        crate::native::settings_pages::browse_models::browse_rows::scene(&mut menu.lists, "long");
        let root = CALayer::new();
        let mut page = BrowseLayers::new(&root, 2.0);
        page.render(&menu, &DARK, 400.0, true);
        let top = scroll_json(&menu.lists, &root, THUMB_NAME);
        assert_eq!(top["bar"]["hidden"], json!(false), "twelve models: the bar shows");
        assert_eq!(top["offset"], json!(0.0));
        assert_eq!(top["max"], json!(12.0 * 46.0 - 230.0));
        // The bar's rectangle is the one the page's numbers give, and moves down with the list.
        let rows = menu.lists.page_rows();
        let (room_top, view) = body_of(&rows);
        let y0 = top["bar"]["y"].as_f64().unwrap();
        assert!(y0 >= room_top && y0 + top["bar"]["h"].as_f64().unwrap() <= room_top + view);
        menu.lists.scroll_by(120.0);
        page.render(&menu, &DARK, 400.0, true);
        let down = scroll_json(&menu.lists, &root, THUMB_NAME);
        assert_eq!(down["offset"], json!(120.0));
        assert!(down["bar"]["y"].as_f64().unwrap() > y0, "the bar went down with the list");
        // Five models: no bar. A missing layer reads as null.
        crate::native::settings_pages::browse_models::browse_rows::scene(&mut menu.lists, "five");
        page.render(&menu, &DARK, 400.0, true);
        assert_eq!(scroll_json(&menu.lists, &root, THUMB_NAME)["bar"]["hidden"], json!(true));
        assert_eq!(scroll_json(&menu.lists, &root, "no-such-layer")["bar"], Value::Null);
    }
}
