//! Turns a raw scan into the list a question uses: one entry per bundle id, same named apps told
//! apart by their folder ("TextEdit in Utilities"), sorted A to Z ignoring case.

use std::collections::BTreeMap;
use std::path::Path;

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
    tell_apart(&mut apps);
    apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(|| a.path.cmp(&b.path)));
    apps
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
