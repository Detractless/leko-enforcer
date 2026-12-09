//! Read the facts the browser classifier needs from a real `.app` folder: Info.plist (XML or
//! binary, read by Foundation), the names inside Contents/Frameworks, helper apps, and the Gecko
//! files. A missing or broken Info.plist gives an error with a reason, never a panic.

use std::fs;
use std::path::Path;

use leko_core::enforcement::browser_guard::AppFacts;

const MAX_LISTED: usize = 2000;

/// Read an app's facts, or say why it has none.
pub fn read_bundle_facts(app: &Path) -> Result<AppFacts, String> {
    let plist_path = app.join("Contents/Info.plist");
    if !plist_path.is_file() {
        return Err(format!("{} has no Info.plist", app.display()));
    }
    let plist = plist::read(&plist_path)?;
    if plist.bundle_id.is_empty() {
        return Err(format!("{} has no bundle id", app.display()));
    }
    let frameworks = app.join("Contents/Frameworks");
    let (framework_names, helper_apps) = list_frameworks(&frameworks);
    Ok(AppFacts {
        bundle_id: plist.bundle_id,
        app_path: app.to_string_lossy().to_string(),
        display_name: plist.display_name,
        bundle_name: plist.bundle_name,
        ls_ui_element: plist.ls_ui_element,
        ls_background_only: plist.ls_background_only,
        url_schemes: plist.url_schemes,
        framework_names,
        helper_apps,
        has_xul: app.join("Contents/MacOS/XUL").exists(),
        has_omni_ja: app.join("Contents/Resources/omni.ja").exists(),
    })
}

fn names_in(dir: &Path) -> Vec<(String, bool)> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    entries
        .flatten()
        .take(MAX_LISTED)
        .map(|entry| {
            let is_symlink = entry.file_type().map(|kind| kind.is_symlink()).unwrap_or(true);
            (entry.file_name().to_string_lossy().to_string(), is_symlink)
        })
        .collect()
}

/// Names in Contents/Frameworks, and every helper `.app` name found in a framework's
/// `Versions/*/Helpers` folder or directly in Frameworks.
fn list_frameworks(frameworks: &Path) -> (Vec<String>, Vec<String>) {
    let mut framework_names = Vec::new();
    let mut helper_apps = Vec::new();
    for (name, _) in names_in(frameworks) {
        if name.ends_with(".app") {
            helper_apps.push(name.clone());
        }
        if name.ends_with(".framework") {
            for (version, is_symlink) in names_in(&frameworks.join(&name).join("Versions")) {
                if is_symlink {
                    continue;
                }
                let helpers = frameworks.join(&name).join("Versions").join(version).join("Helpers");
                helper_apps.extend(names_in(&helpers).into_iter().map(|(helper, _)| helper).filter(|helper| helper.ends_with(".app")));
            }
        }
        framework_names.push(name);
    }
    framework_names.sort();
    helper_apps.sort();
    helper_apps.dedup();
    (framework_names, helper_apps)
}

/// The few Info.plist values the classifier uses.
#[derive(Default)]
struct PlistFacts {
    bundle_id: String,
    display_name: Option<String>,
    bundle_name: Option<String>,
    ls_ui_element: bool,
    ls_background_only: bool,
    url_schemes: Vec<String>,
}

#[cfg(target_os = "macos")]
mod plist {
    use super::PlistFacts;
    use crate::objc::{objc_autoreleasePoolPop, objc_autoreleasePoolPush, objc_getClass, objc_msgSend, sel_registerName, Id, Sel};
    use std::ffi::{c_char, CStr, CString};
    use std::path::Path;

    #[link(name = "Foundation", kind = "framework")]
    extern "C" {}

    unsafe fn sel(name: &'static [u8]) -> Sel {
        sel_registerName(name.as_ptr().cast())
    }
    unsafe fn class(name: &'static [u8]) -> Id {
        objc_getClass(name.as_ptr().cast())
    }
    unsafe fn call_id(receiver: Id, name: &'static [u8], arg: Id) -> Id {
        let f: unsafe extern "C" fn(Id, Sel, Id) -> Id = std::mem::transmute(objc_msgSend as *const ());
        f(receiver, sel(name), arg)
    }
    unsafe fn is_kind(object: Id, wanted: &'static [u8]) -> bool {
        if object.is_null() {
            return false;
        }
        let f: unsafe extern "C" fn(Id, Sel, Id) -> i8 = std::mem::transmute(objc_msgSend as *const ());
        f(object, sel(b"isKindOfClass:\0"), class(wanted)) != 0
    }
    unsafe fn ns_string(text: &str) -> Option<Id> {
        let c_text = CString::new(text).ok()?;
        let f: unsafe extern "C" fn(Id, Sel, *const c_char) -> Id = std::mem::transmute(objc_msgSend as *const ());
        let made = f(class(b"NSString\0"), sel(b"stringWithUTF8String:\0"), c_text.as_ptr());
        (!made.is_null()).then_some(made)
    }
    unsafe fn rust_string(value: Id) -> Option<String> {
        if !is_kind(value, b"NSString\0") {
            return None;
        }
        let f: unsafe extern "C" fn(Id, Sel) -> *const c_char = std::mem::transmute(objc_msgSend as *const ());
        let bytes = f(value, sel(b"UTF8String\0"));
        if bytes.is_null() {
            return None;
        }
        Some(CStr::from_ptr(bytes).to_string_lossy().into_owned())
    }
    unsafe fn value_for(dict: Id, key: &str) -> Id {
        match ns_string(key) {
            Some(key) => call_id(dict, b"objectForKey:\0", key),
            None => std::ptr::null_mut(),
        }
    }
    unsafe fn flag(dict: Id, key: &str) -> bool {
        let value = value_for(dict, key);
        if !is_kind(value, b"NSNumber\0") && !is_kind(value, b"NSString\0") {
            return false;
        }
        let f: unsafe extern "C" fn(Id, Sel) -> i8 = std::mem::transmute(objc_msgSend as *const ());
        f(value, sel(b"boolValue\0")) != 0
    }
    unsafe fn array_items(array: Id) -> Vec<Id> {
        if !is_kind(array, b"NSArray\0") {
            return Vec::new();
        }
        let count: unsafe extern "C" fn(Id, Sel) -> usize = std::mem::transmute(objc_msgSend as *const ());
        let at: unsafe extern "C" fn(Id, Sel, usize) -> Id = std::mem::transmute(objc_msgSend as *const ());
        let total = count(array, sel(b"count\0")).min(256);
        (0..total).map(|index| at(array, sel(b"objectAtIndex:\0"), index)).collect()
    }

    unsafe fn extract(dict: Id) -> PlistFacts {
        let text = |key: &str| rust_string(value_for(dict, key)).filter(|value| !value.is_empty());
        let mut url_schemes = Vec::new();
        for entry in array_items(value_for(dict, "CFBundleURLTypes")) {
            if !is_kind(entry, b"NSDictionary\0") {
                continue;
            }
            for scheme in array_items(value_for(entry, "CFBundleURLSchemes")) {
                if let Some(scheme) = rust_string(scheme) {
                    url_schemes.push(scheme.to_lowercase());
                }
            }
        }
        PlistFacts {
            bundle_id: text("CFBundleIdentifier").unwrap_or_default(),
            display_name: text("CFBundleDisplayName"),
            bundle_name: text("CFBundleName"),
            ls_ui_element: flag(dict, "LSUIElement"),
            ls_background_only: flag(dict, "LSBackgroundOnly"),
            url_schemes,
        }
    }

    /// Read an XML or binary plist file through Foundation. A file that is not a plist
    /// dictionary is an error.
    pub fn read(path: &Path) -> Result<PlistFacts, String> {
        let text = path.to_str().ok_or_else(|| "the Info.plist path is not text".to_string())?;
        unsafe {
            let pool = objc_autoreleasePoolPush();
            let result = match ns_string(text) {
                None => Err("the Info.plist path cannot be read".to_string()),
                Some(file) => {
                    let dict = call_id(class(b"NSDictionary\0"), b"dictionaryWithContentsOfFile:\0", file);
                    if is_kind(dict, b"NSDictionary\0") {
                        Ok(extract(dict))
                    } else {
                        Err(format!("{} is not a readable Info.plist", path.display()))
                    }
                }
            };
            objc_autoreleasePoolPop(pool);
            result
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod plist {
    use super::PlistFacts;
    use std::path::Path;

    pub fn read(_path: &Path) -> Result<PlistFacts, String> {
        Err("Reading app bundles requires macOS.".to_string())
    }
}
