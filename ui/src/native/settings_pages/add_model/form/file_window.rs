//! The system window that picks one model file. It only gives back a path: the file is never
//! read, copied, moved or deleted here. The window is opened with plain message sends, so no new
//! crate feature is needed. A test gives the path itself and never opens a window.

#[cfg(test)]
use std::sync::Mutex;

#[cfg(test)]
static CHOICE: Mutex<Option<Option<String>>> = Mutex::new(None);

/// Makes `choose` give `path` (or none, as a closed window) instead of opening a window; tests
/// only. `None` takes the stand-in away, and then `choose` gives none in a test.
#[cfg(test)]
pub fn use_choice(path: Option<Option<String>>) { *CHOICE.lock().unwrap_or_else(|p| p.into_inner()) = path; }

/// The path of the file the user picked, or none when the window was closed.
#[cfg(test)]
pub fn choose() -> Option<String> { CHOICE.lock().unwrap_or_else(|p| p.into_inner()).clone().flatten() }

/// The path of the file the user picked, or none when the window was closed.
#[cfg(all(target_os = "macos", not(test)))]
pub fn choose() -> Option<String> {
    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject, Bool};
    use objc2::msg_send;
    use objc2_foundation::NSString;

    // The window belongs to the main thread; from any other the answer is none.
    let main = objc2::MainThreadMarker::new()?;
    // The bar has no Dock icon, so without this the window could open behind the app in front.
    #[allow(deprecated)]
    objc2_app_kit::NSApplication::sharedApplication(main).activateIgnoringOtherApps(true);
    let class = AnyClass::get(c"NSOpenPanel")?;
    unsafe {
        let panel: Option<Retained<AnyObject>> = msg_send![class, openPanel];
        let panel = panel?;
        let _: () = msg_send![&*panel, setCanChooseFiles: Bool::YES];
        let _: () = msg_send![&*panel, setCanChooseDirectories: Bool::NO];
        let _: () = msg_send![&*panel, setAllowsMultipleSelection: Bool::NO];
        let _: () = msg_send![&*panel, setMessage: &*NSString::from_str("Choose a model file (.gguf)")];
        let answer: isize = msg_send![&*panel, runModal];
        if answer != 1 { return None; }
        let url: Option<Retained<AnyObject>> = msg_send![&*panel, URL];
        let path: Option<Retained<NSString>> = msg_send![&*url?, path];
        path.map(|p| p.to_string())
    }
}

#[cfg(all(not(target_os = "macos"), not(test)))]
pub fn choose() -> Option<String> { None }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stand_in_gives_a_path_or_a_closed_window_and_no_window_opens() {
        use_choice(Some(Some("/data/a/model.gguf".to_string())));
        assert_eq!(choose().as_deref(), Some("/data/a/model.gguf"));
        use_choice(Some(None));
        assert_eq!(choose(), None);
        use_choice(None);
        assert_eq!(choose(), None, "with no stand-in a test never opens a window");
    }
}
