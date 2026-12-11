//! A craving for a site. A blocked site gets one calm line and how long the block lasts, with no
//! way out offered; a site nothing blocks gets an offer to block it for an hour.

use leko_core::domain::ProofNow;

use crate::dialog::actions::DialogueFrame;
use crate::dialog::block_sites::{named_sites, say_site};
use crate::dialog::setup::rule_view::clock_time;
use crate::dialog::setup::LiveSetupSnapshot;
use crate::dialog::spec;
use crate::dialog::term_help::focus_offer;

const CRAVINGS: &[&str] = &[
    "really want to", "i want to watch", "i want to go on", "i want to check", "i want to scroll", "dying to",
    "craving", "so tempted", "i need to check", "i wanna watch", "i wanna check", "i wanna go on",
];
/// Words that make the sentence a request, which the router handles instead.
const REQUESTS: &[&str] = &[
    "block", "unblock", "pass", "turn off", "turn on", "disable", "pause", "seal", "delete", "remove", "unlock", "stop",
];

/// The urge reply, when the plain sentence is a craving for a named site.
pub fn answer(frame: &mut DialogueFrame, plain: &str, snap: &LiveSetupSnapshot, now: &ProofNow) -> Option<String> {
    let padded = format!(" {plain} ");
    if !CRAVINGS.iter().any(|c| padded.contains(&format!(" {c} "))) {
        return None;
    }
    if REQUESTS.iter().any(|r| padded.contains(&format!(" {r} "))) {
        return None;
    }
    let site = named_sites(plain).into_iter().next()?;
    if snap.unreadable {
        return Some(spec::say("urge.wait_ten", &[]));
    }
    let blocking = snap
        .covering(&site)
        .into_iter()
        .filter(|v| v.enabled && v.active_now && v.pass_ends.is_none())
        .max_by_key(|v| v.ends_at.map_or(i64::MAX, |t| t.timestamp()));
    let Some(view) = blocking else { return Some(focus_offer::offer_site(frame, &site)) };
    let name = say_site(&site);
    Some(match view.ends_at {
        Some(end) => {
            let left = ((end - now.moment.utc).num_seconds().max(60) + 59) / 60;
            let left = left.to_string();
            let time = clock_time(end, now);
            let slots = [("site", name.as_str()), ("rule", view.name.as_str()), ("left", left.as_str()), ("time", time.as_str())];
            spec::say("urge.still_blocked_until", &slots)
        }
        None => spec::say("urge.still_blocked", &[("site", &name), ("rule", &view.name)]),
    })
}
