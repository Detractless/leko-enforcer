//! Turns a raw scan into the list a question uses: one entry per bundle id, same named apps told
//! apart by their folder ("TextEdit in Utilities"), sorted A to Z ignoring case.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::RwLock;

use super::InstalledApp;

/// The finished list for `found`, which is in scan order (earlier folders win a repeat).
pub fn finish(found: Vec<InstalledApp>) -> Vec<InstalledApp> {
    let mut apps: Vec<InstalledApp> = Vec::with_capacity(found.len());
    for app in found {
        let same = apps.iter_mut().find(|kept| kept.path == app.path || (!app.bundle_id.is_empty() && kept.bundle_id == app.bundle_id));
        match same {
            Some(kept) => kept.running |= app.running,
            None => apps.push(app),
        }
    }
    remember_names(&apps);
    tell_apart(&mut apps);
    apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(|| a.path.cmp(&b.path)));
    apps
}

/// The plain name of every app any list has held, by bundle id, so a card can show a saved rule's
/// app by name. A rule stores only the id; an id no list has seen keeps showing as the id.
static NAMES: RwLock<BTreeMap<String, String>> = RwLock::new(BTreeMap::new());

fn remember_names(apps: &[InstalledApp]) {
    if let Ok(mut names) = NAMES.write() {
        for app in apps.iter().filter(|app| !app.bundle_id.is_empty()) {
            names.insert(app.bundle_id.clone(), app.name.clone());
        }
    }
}

/// The plain name of the app with `bundle_id`, once any app list has found it.
pub fn name_of(bundle_id: &str) -> Option<String> {
    NAMES.read().ok().and_then(|names| names.get(bundle_id).cloned())
}

/// Gives every app that shares its name with another the folder it lives in.
fn tell_apart(apps: &mut [InstalledApp]) {
    let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, app) in apps.iter().enumerate() {
        groups.entry(app.name.to_lowercase()).or_default().push(i);
    }
    for members in groups.values().filter(|members| members.len() > 1) {
        let short: Vec<String> = members.iter().map(|&i| folder_name(&apps[i].path)).collect();
        let all_differ = short.iter().enumerate().all(|(n, s)| short.iter().skip(n + 1).all(|t| t != s));
        for (n, &i) in members.iter().enumerate() {
            let place = if all_differ { short[n].clone() } else { folder_path(&apps[i].path) };
            apps[i].name = format!("{} in {place}", apps[i].name);
        }
    }
}

/// The name of the folder an app sits in: "Utilities".
fn folder_name(app: &Path) -> String {
    app.parent().and_then(|p| p.file_name()).and_then(|n| n.to_str()).unwrap_or("this folder").to_string()
}

/// The whole folder, with the home folder written as `~`: "~/Applications".
fn folder_path(app: &Path) -> String {
    let parent = app.parent().unwrap_or(app);
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    match home.as_deref().and_then(|h| parent.strip_prefix(h).ok()) {
        Some(rest) => format!("~/{}", rest.display()),
        None => parent.display().to_string(),
    }
}
