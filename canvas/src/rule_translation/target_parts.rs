//! What a drawn rule applies to: apps by their real app id, websites, topics or the whole Mac.

use leko_core::app_catalog::name_match::normalize;
use leko_core::app_catalog::InstalledApp;
use leko_core::models::schedule::Sharing;
use leko_core::models::{DeviceAction, Target, UsageLimit};

use super::{is_community, listed, Around, Missing, Part};

/// The target this part draws, or None when the part is not a target.
pub(super) fn target(part: &Part, around: &Around, notes: &mut Vec<String>) -> Option<Result<Target, Missing>> {
    let community = is_community(&part.kind);
    let has = |key: &str| community && part.fields.contains_key(key);
    Some(match part.kind.as_str() {
        "leko_specific_apps" => app_ids(part, around.apps).map(|apps| Target::SpecificApps { apps }),
        "leko_allow_apps" => app_ids(part, around.apps).map(|allowed_apps| Target::AllowOnlyApps { allowed_apps }),
        "leko_specific_sites" => sites(part).map(|sites| Target::SpecificWebsites { sites }),
        "leko_allow_sites" => allowed_sites(part),
        "leko_topic_sites" => described(part, "TOPICS"),
        "leko_custom_site" => described(part, "DESCRIPTION"),
        // The real action comes from the penalty once every part is read.
        "leko_device" => Ok(Target::WholeDevice { action: DeviceAction::LockScreen }),
        _ if has("APPS") => installed_of_list(part, around.apps, notes).map(|apps| Target::SpecificApps { apps }),
        _ if has("SITES") => sites(part).map(|sites| Target::SpecificWebsites { sites }),
        _ if has("TOPICS") => described(part, "TOPICS"),
        _ => return None,
    })
}

/// The ids of every installed app with this name. Two copies of one app both count.
pub(super) fn ids_of(name: &str, apps: &[InstalledApp]) -> Vec<String> {
    let wanted = normalize(name);
    let mut ids: Vec<String> = apps
        .iter()
        .filter(|app| !app.bundle_id.is_empty())
        .filter(|app| {
            let named = !wanted.is_empty() && (normalize(&app.name) == wanted || normalize(&app.file_name) == wanted);
            named || app.bundle_id.eq_ignore_ascii_case(name)
        })
        .map(|app| app.bundle_id.clone())
        .collect();
    ids.sort();
    ids.dedup();
    ids
}

fn quoted(names: &[String]) -> String {
    names.iter().map(|name| format!("“{name}”")).collect::<Vec<_>>().join(", ")
}

/// Splits a list of app names into the ids found and the names that are not installed.
fn split_by_installed(text: &str, apps: &[InstalledApp]) -> (Vec<String>, Vec<String>) {
    let (mut ids, mut unknown) = (Vec::new(), Vec::new());
    for name in listed(text) {
        let found = ids_of(&name, apps);
        if found.is_empty() {
            unknown.push(name);
        }
        ids.extend(found.into_iter().filter(|id| !ids.contains(id)).collect::<Vec<_>>());
    }
    (ids, unknown)
}

fn app_ids(part: &Part, apps: &[InstalledApp]) -> Result<Vec<String>, Missing> {
    let (ids, unknown) = split_by_installed(part.text("APPS"), apps);
    if !unknown.is_empty() {
        return Err(part.missing(format!("names an app that isn’t on this Mac: {}.", quoted(&unknown))));
    }
    if ids.is_empty() {
        return Err(part.missing("names no app."));
    }
    Ok(ids)
}

/// A community list names many apps nobody has all of, so the installed ones are used and the
/// others are told to the user.
fn installed_of_list(part: &Part, apps: &[InstalledApp], notes: &mut Vec<String>) -> Result<Vec<String>, Missing> {
    let (ids, unknown) = split_by_installed(part.text("APPS"), apps);
    if ids.is_empty() {
        return Err(part.missing("lists only apps that aren’t on this Mac."));
    }
    if !unknown.is_empty() {
        notes.push(format!("Not on this Mac, so left out: {}.", unknown.join(", ")));
    }
    Ok(ids)
}

/// The site without its scheme, and whether it names one section of the site.
fn site_and_section(site: &str) -> (&str, bool) {
    let lower = site.to_ascii_lowercase();
    let scheme = ["https://", "http://"].iter().find(|scheme| lower.starts_with(**scheme)).map_or(0, |scheme| scheme.len());
    let bare = site[scheme..].trim_end_matches('/');
    (bare, bare.contains('/'))
}

fn is_site(site: &str) -> bool {
    let host = site_and_section(site).0.split('/').next().unwrap_or("");
    let plain = host.chars().all(|c| c.is_alphanumeric() || matches!(c, '.' | '-'));
    plain && host.contains('.') && host.split('.').all(|label| !label.is_empty())
}

fn sites(part: &Part) -> Result<Vec<String>, Missing> {
    let sites = listed(part.text("SITES"));
    let odd: Vec<String> = sites.iter().filter(|site| !is_site(site)).cloned().collect();
    if !odd.is_empty() {
        return Err(part.missing(format!("needs a web address such as youtube.com instead of {}.", quoted(&odd))));
    }
    if sites.is_empty() {
        return Err(part.missing("names no website."));
    }
    Ok(sites.iter().map(|site| site_and_section(site).0.to_ascii_lowercase()).collect())
}

fn allowed_sites(part: &Part) -> Result<Target, Missing> {
    if !part.text("TOPICS").is_empty() {
        return Err(part.missing("allows topics, which Leko can’t judge yet. Clear the topics to allow only the websites."));
    }
    let allowed_sites = sites(part)?;
    if allowed_sites.iter().any(|site| site_and_section(site).1) {
        return Err(part.missing("allows one section of a website. Leko can only allow whole websites."));
    }
    Ok(Target::AllowOnlyWebsites { allowed_sites, allowed_topics: Vec::new() })
}

/// Topics and descriptions are both judged page by page from their words. The blocker reads the
/// words from this kind of rule only, not from a list of topics.
fn described(part: &Part, key: &str) -> Result<Target, Missing> {
    let text = part.text(key);
    if text.is_empty() {
        return Err(part.missing("has no words to judge pages by."));
    }
    Ok(Target::CustomWebsiteRule { text: text.to_string(), yes_description: None, no_description: None })
}

/// What a penalty part does to the whole device, or None when the part is no such penalty. A rule
/// from an earlier page holds the action in its target part instead.
pub(super) fn device_action(part: &Part) -> Option<Result<DeviceAction, Missing>> {
    Some(match (part.kind.as_str(), part.text("ACTION")) {
        ("leko_lock", _) | ("leko_device", "Lock screen") => Ok(DeviceAction::LockScreen),
        ("leko_logout", _) | ("leko_device", "Log off") => Ok(DeviceAction::Logoff),
        ("leko_shutdown", _) | ("leko_device", "Shut down") => Ok(DeviceAction::Shutdown),
        ("leko_restart", _) | ("leko_device", "Restart") => Err(part.missing("asks for a restart, which Leko can’t do on a Mac yet.")),
        ("leko_device", "") => return None,
        ("leko_device", _) => Err(part.missing("has an action Leko doesn’t know.")),
        _ => return None,
    })
}

/// Why this target cannot have this limit, if so. Time is only counted for whole apps and sites.
pub(super) fn limit_refusal(target: &Target, limit: Option<&UsageLimit>) -> Option<&'static str> {
    let limit = limit?;
    match target {
        Target::WholeDevice { .. } => return Some("can’t be counted for the whole device yet."),
        Target::CustomWebsiteRule { .. } | Target::TopicDetectedWebsites { .. } => {
            return Some("can’t be counted for topics or descriptions yet, only for named websites and apps.");
        }
        Target::SpecificWebsites { sites } if sites.iter().any(|site| site_and_section(site).1) => {
            return Some("can’t be counted for one section of a website yet.");
        }
        _ => {}
    }
    let separate = matches!(limit, UsageLimit::TimeLimit { sharing: Sharing::Separate, .. });
    if separate && !matches!(target, Target::SpecificWebsites { .. }) {
        return Some("can only be separate for each website, not for each app.");
    }
    None
}
