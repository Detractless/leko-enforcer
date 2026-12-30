//! The Mac menu bar. Without it ⌘C, ⌘V, ⌘W and ⌘Q do nothing in a web view window. Undo is not
//! here on purpose: the page has its own.

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, Sel};
use objc2::{define_class, msg_send, sel, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{NSApplication, NSMenu, NSMenuItem};
use objc2_foundation::NSString;

struct QuitAsk {
    quit: Box<dyn Fn()>,
}

define_class!(
    // SAFETY: NSObject has no subclassing rules, and this class has no Drop of its own.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "LekoCanvasQuit"]
    #[ivars = QuitAsk]
    struct QuitTarget;

    impl QuitTarget {
        #[unsafe(method(quitLeko:))]
        fn quit_leko(&self, _sender: Option<&AnyObject>) {
            (self.ivars().quit)();
        }
    }
);

fn add(menu: &NSMenu, title: &str, action: Sel, key: &str) -> Retained<NSMenuItem> {
    // SAFETY: each action is a real selector that takes the sender, as menu items expect.
    unsafe { menu.addItemWithTitle_action_keyEquivalent(&NSString::from_str(title), Some(action), &NSString::from_str(key)) }
}

fn menu(title: &str, mtm: MainThreadMarker) -> Retained<NSMenu> {
    NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(title))
}

/// Installs the menu bar. `quit` runs on ⌘Q, so the page can save before the program ends.
pub fn install(quit: impl Fn() + 'static) {
    let Some(mtm) = MainThreadMarker::new() else { return };

    let app_menu = menu("Leko", mtm);
    add(&app_menu, "Hide Leko", sel!(hide:), "h");
    app_menu.addItem(&NSMenuItem::separatorItem(mtm));
    let quit_item = add(&app_menu, "Quit Leko", sel!(quitLeko:), "q");
    let target = QuitTarget::alloc(mtm).set_ivars(QuitAsk { quit: Box::new(quit) });
    // SAFETY: the plain init of NSObject.
    let target: Retained<QuitTarget> = unsafe { msg_send![super(target), init] };
    // SAFETY: the target answers `quitLeko:`. A menu item does not keep its target alive, so the
    // target is given away for the life of the program.
    unsafe { quit_item.setTarget(Some(&*Retained::into_raw(target).cast::<AnyObject>())) };

    let edit_menu = menu("Edit", mtm);
    add(&edit_menu, "Cut", sel!(cut:), "x");
    add(&edit_menu, "Copy", sel!(copy:), "c");
    add(&edit_menu, "Paste", sel!(paste:), "v");
    add(&edit_menu, "Select All", sel!(selectAll:), "a");

    let window_menu = menu("Window", mtm);
    add(&window_menu, "Minimize", sel!(performMiniaturize:), "m");
    add(&window_menu, "Close", sel!(performClose:), "w");

    let bar = menu("", mtm);
    for part in [&app_menu, &edit_menu, &window_menu] {
        let holder = NSMenuItem::new(mtm);
        holder.setSubmenu(Some(part));
        bar.addItem(&holder);
    }
    NSApplication::sharedApplication(mtm).setMainMenu(Some(&bar));
}
