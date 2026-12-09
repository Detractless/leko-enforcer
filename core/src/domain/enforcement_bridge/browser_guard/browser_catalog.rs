//! The one known-browser list. Browsers are matched by exact bundle id; helper processes
//! (`<main>.helper`, `<main>.helper.renderer`, ...) fold into their main app.

/// Which native messaging host manifest a browser reads, if Leko has an extension for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostManifestKind {
    /// Chromium-style manifest with `allowed_origins`.
    Chromium,
    /// Mozilla-style manifest with `allowed_extensions`.
    Mozilla,
    /// No Leko extension exists for this browser, so it always counts as unprotected.
    Unsupported,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KnownBrowser {
    pub bundle_id: &'static str,
    pub name: &'static str,
    /// Folder under home that exists once the browser has been used on this Mac.
    pub data_root: &'static str,
    /// Folder under home holding native host manifests.
    pub manifest_dir: &'static str,
    pub manifest_kind: HostManifestKind,
}

const fn chromium(bundle_id: &'static str, name: &'static str, data_root: &'static str, manifest_dir: &'static str) -> KnownBrowser {
    KnownBrowser { bundle_id, name, data_root, manifest_dir, manifest_kind: HostManifestKind::Chromium }
}

const fn mozilla(bundle_id: &'static str, name: &'static str) -> KnownBrowser {
    KnownBrowser {
        bundle_id,
        name,
        data_root: "Library/Application Support/Mozilla",
        manifest_dir: "Library/Application Support/Mozilla/NativeMessagingHosts",
        manifest_kind: HostManifestKind::Mozilla,
    }
}

const fn unsupported(bundle_id: &'static str, name: &'static str) -> KnownBrowser {
    KnownBrowser { bundle_id, name, data_root: "", manifest_dir: "", manifest_kind: HostManifestKind::Unsupported }
}

/// Every browser the guard judges, in display order.
pub const KNOWN_BROWSERS: [KnownBrowser; 16] = [
    unsupported("com.apple.Safari", "Safari"),
    chromium("com.google.Chrome", "Chrome", "Library/Application Support/Google/Chrome", "Library/Application Support/Google/Chrome/NativeMessagingHosts"),
    chromium("org.chromium.Chromium", "Chromium", "Library/Application Support/Chromium", "Library/Application Support/Chromium/NativeMessagingHosts"),
    chromium("com.brave.Browser", "Brave", "Library/Application Support/BraveSoftware/Brave-Browser", "Library/Application Support/BraveSoftware/Brave-Browser/NativeMessagingHosts"),
    chromium("company.thebrowser.Browser", "Arc", "Library/Application Support/Arc/User Data", "Library/Application Support/Arc/User Data/NativeMessagingHosts"),
    chromium("com.microsoft.edgemac", "Edge", "Library/Application Support/Microsoft Edge", "Library/Application Support/Microsoft Edge/NativeMessagingHosts"),
    chromium("com.operasoftware.Opera", "Opera", "Library/Application Support/com.operasoftware.Opera", "Library/Application Support/com.operasoftware.Opera/NativeMessagingHosts"),
    unsupported("com.operasoftware.OperaGX", "Opera GX"),
    chromium("com.vivaldi.Vivaldi", "Vivaldi", "Library/Application Support/Vivaldi", "Library/Application Support/Vivaldi/NativeMessagingHosts"),
    mozilla("org.mozilla.firefox", "Firefox"),
    mozilla("org.mozilla.firefoxdeveloperedition", "Firefox Developer Edition"),
    unsupported("app.zen-browser.zen", "Zen"),
    unsupported("com.kagi.kagimacOS", "Orion"),
    unsupported("com.duckduckgo.macos.browser", "DuckDuckGo"),
    unsupported("org.torproject.torbrowser", "Tor Browser"),
    unsupported("com.sigmaos.sigmaos.macos", "SigmaOS"),
];

/// The known browser with exactly this bundle id.
pub fn browser_by_bundle_id(bundle_id: &str) -> Option<&'static KnownBrowser> {
    KNOWN_BROWSERS.iter().find(|browser| browser.bundle_id == bundle_id)
}

/// The known browser a bundle id belongs to: the main app itself, or one of its helpers
/// (`com.vivaldi.Vivaldi.helper`, `com.google.Chrome.helper.renderer`). A look-alike such as
/// `com.google.ChromeX` or `com.google.Chrome.evil` never folds into Chrome.
pub fn fold_to_browser(bundle_id: &str) -> Option<&'static KnownBrowser> {
    if let Some(browser) = browser_by_bundle_id(bundle_id) {
        return Some(browser);
    }
    KNOWN_BROWSERS.iter().find(|browser| {
        bundle_id
            .strip_prefix(browser.bundle_id)
            .and_then(|rest| rest.strip_prefix(".helper"))
            .map(|rest| rest.is_empty() || rest.starts_with('.'))
            .unwrap_or(false)
    })
}

/// The display name for a bundle id: the known browser's name, else "a browser" (never the id).
pub fn spoken_name(bundle_id: &str) -> &'static str {
    fold_to_browser(bundle_id).map(|browser| browser.name).unwrap_or("a browser")
}
