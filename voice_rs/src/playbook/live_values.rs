//! The five live values a learned reply may hold, filled on the turn from the clock, the saved
//! rules and the scanned apps. Each calls code that already answers the same question; the
//! words around the value come from `maeve.toml`. A value that cannot be read gives None, so the
//! entry is skipped and the turn goes on to the router.

use std::path::Path;

use leko_core::domain::ProofNow;

use crate::dialog::setup::{self, rule_view::clock_time, AppCatalog, LiveSetupSnapshot};
use crate::dialog::spec::spec_wording::counts::{minutes_text, wait_minutes};
use crate::dialog::spec::{self, placeholders};

/// What the values are read from on one turn.
pub struct LiveCtx<'a> {
    pub now: &'a ProofNow,
    pub rules_path: &'a Path,
    pub apps: &'a AppCatalog,
}

impl LiveCtx<'_> {
    fn snapshot(&self) -> Option<LiveSetupSnapshot> {
        let snap = setup::snapshot(self.rules_path, self.apps, self.now);
        (!snap.unreadable).then_some(snap)
    }

    fn value(&self, name: &str) -> Option<String> {
        match name {
            "local_time" => Some(spec::say("playbook.local_time", &[("time", &clock_time(self.now.moment.utc, self.now))])),
            "local_day" => {
                let day = self.now.moment.utc.with_timezone(&self.now.moment.zone).format("%A").to_string();
                Some(spec::say("playbook.local_day", &[("day", &day)]))
            }
            "active_rules_summary" => self.rules_summary(),
            "rule_time_left" => self.time_left(),
            "app_local_status" => {
                let count = self.apps.apps().len();
                (count > 0).then(|| spec::say("playbook.apps_seen", &[("count", &count.to_string())]))
            }
            _ => None,
        }
    }

    fn rules_summary(&self) -> Option<String> {
        let snap = self.snapshot()?;
        // The count is every saved rule, so "none on" is never read as "none set up".
        let saved = snap.rules.len();
        if saved == 0 {
            return Some(spec::say("playbook.rules_none", &[]));
        }
        let count = if saved == 1 { spec::say("status.count_one", &[]) } else { spec::say("status.count_many", &[("n", &saved.to_string())]) };
        let on: Vec<&str> = snap.rules.iter().filter(|r| r.enabled && r.active_now).map(|r| r.name.as_str()).collect();
        if on.is_empty() {
            return Some(spec::say("playbook.rules_all_off", &[("count", &count)]));
        }
        Some(spec::say("playbook.rules_some", &[("count", &count), ("items", &on.join(", "))]))
    }

    /// The shortest wait among the rules that are on: a rule ending or a countdown unlock.
    fn time_left(&self) -> Option<String> {
        let snap = self.snapshot()?;
        let now = self.now.moment.utc;
        let ends = snap.rules.iter().filter(|r| r.enabled && r.active_now).filter_map(|r| r.ends_at).map(|at| (at - now).num_seconds());
        let unlocks = snap.rules.iter().filter_map(|r| r.unlock_left_secs).map(|secs| secs as i64);
        let left = ends.chain(unlocks).filter(|secs| *secs > 0).min()?;
        Some(spec::say("playbook.time_left", &[("minutes", &minutes_text(wait_minutes(left as u64)))]))
    }
}

/// `template` with every live value filled, or None when one cannot be.
pub fn fill(template: &str, live: &LiveCtx) -> Option<String> {
    let values: Vec<(String, String)> = placeholders(template).into_iter().map(|name| live.value(&name).map(|v| (name, v))).collect::<Option<_>>()?;
    let slots: Vec<(&str, &str)> = values.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    Some(spec::fill(template, &slots, &|_| None))
}
