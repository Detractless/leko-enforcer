//! Decide from an app's facts whether it is a real web browser. Pure: no file, process or clock.
//! Chromium and Gecko browsers count; desktop apps built on Electron, Chromium Embedded or nwjs,
//! menu bar helpers, macOS itself, Leko and mail or reference apps never do.

use super::super::browser_catalog::browser_by_bundle_id;

/// Framework folder names that mean "a desktop app with a web view inside", never a browser.
pub const EMBEDDED_FRAMEWORKS: [&str; 3] =
    ["Electron Framework.framework", "Chromium Embedded Framework.framework", "nwjs Framework.framework"];

/// What was read from one `.app` folder.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AppFacts {
    pub bundle_id: String,
    /// Full path of the `.app` folder.
    pub app_path: String,
    pub display_name: Option<String>,
    pub bundle_name: Option<String>,
    pub ls_ui_element: bool,
    pub ls_background_only: bool,
    /// Lowercase URL schemes the app registers (CFBundleURLSchemes).
    pub url_schemes: Vec<String>,
    /// File names inside Contents/Frameworks.
    pub framework_names: Vec<String>,
    /// Names of helper `.app` bundles found inside a framework's Helpers folder or in Frameworks.
    pub helper_apps: Vec<String>,
    /// Contents/MacOS/XUL exists.
    pub has_xul: bool,
    /// Contents/Resources/omni.ja exists.
    pub has_omni_ja: bool,
}

impl AppFacts {
    fn looks_like_bundle_id(text: &str) -> bool {
        text.contains('.') && !text.contains(' ')
    }

    /// The plain name to show or speak: CFBundleDisplayName, then CFBundleName, then the `.app`
    /// file name. A candidate that is just the bundle id is skipped, so an id is never shown.
    pub fn app_name(&self) -> String {
        let file_name = self
            .app_path
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or("")
            .trim_end_matches(".app")
            .to_string();
        [self.display_name.clone(), self.bundle_name.clone(), Some(file_name)]
            .into_iter()
            .flatten()
            .map(|name| name.trim().to_string())
            .find(|name| !name.is_empty() && name != &self.bundle_id && !Self::looks_like_bundle_id(name))
            .unwrap_or_else(|| "a browser".to_string())
    }
}

/// The answer for one app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BrowserVerdict {
    Browser { name: String, why: &'static str },
    NotBrowser { why: String },
}

impl BrowserVerdict {
    pub fn is_browser(&self) -> bool {
        matches!(self, BrowserVerdict::Browser { .. })
    }
}

fn is_helper_app(name: &str) -> bool {
    name.ends_with(".app") && (name.contains(" Helper") || name.ends_with("(Renderer).app"))
}

fn has_chromium_engine(facts: &AppFacts) -> bool {
    let framework = facts.framework_names.iter().any(|name| name.ends_with(" Framework.framework"));
    framework && facts.helper_apps.iter().any(|name| is_helper_app(name))
}

fn not(bundle_id: &str, why: &str) -> BrowserVerdict {
    BrowserVerdict::NotBrowser { why: format!("{bundle_id}: {why}") }
}

/// Decide whether an app is a browser. The 16 seeded browsers always count; everything else must
/// pass the checks in order.
pub fn classify(facts: &AppFacts) -> BrowserVerdict {
    let id = facts.bundle_id.as_str();
    if id.is_empty() {
        return BrowserVerdict::NotBrowser { why: "no bundle id".to_string() };
    }
    let name = facts.app_name();
    if browser_by_bundle_id(id).is_some() {
        return BrowserVerdict::Browser { name, why: "seed list" };
    }
    if facts.app_path.starts_with("/System/") || id.starts_with("com.apple.") {
        return not(id, "system app");
    }
    if id.starts_with("com.leko.") || id == "com.leko" {
        return not(id, "Leko");
    }
    if facts.ls_ui_element || facts.ls_background_only {
        return not(id, "menu bar or background app");
    }
    if let Some(found) = EMBEDDED_FRAMEWORKS.iter().find(|name| facts.framework_names.iter().any(|have| have == *name)) {
        return not(id, &format!("desktop app ({found})"));
    }
    let web = ["http", "https"].iter().all(|scheme| facts.url_schemes.iter().any(|have| have == scheme));
    if has_chromium_engine(facts) {
        return BrowserVerdict::Browser { name, why: "chromium engine" };
    }
    if facts.has_xul && facts.has_omni_ja {
        return if web {
            BrowserVerdict::Browser { name, why: "gecko engine with http and https" }
        } else {
            not(id, "gecko app without http and https")
        };
    }
    if web {
        return BrowserVerdict::Browser { name, why: "registers http and https" };
    }
    not(id, "not a browser")
}
