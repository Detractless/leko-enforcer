//! The usage clock of the enforce loop. It keeps `usage-state.json` and today's day file in
//! memory, credits each tick once to both, and decides when they are written to disk.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use chrono::{DateTime, Utc};
use leko_core::clock::Moment;
use leko_core::enforcement::browser_guard::{fold_to_browser, read_json, status_path, GuardStatus};
use leko_core::services::usage_days::{days_dir, DayStore, DayTick};
use leko_core::services::{load_usage_state, UsageStateFile};

use super::daemon_site::fetch_domain;
use super::tick_credit::{cap_for, TickCredit};
use super::write_gate::WriteGate;
use crate::services::os_executor::ForegroundActivity;
use crate::services::usage_tracker::save_usage_safe;

/// A visit counts as a new open when the browser comes back after more than this.
const AWAY_SECONDS: i64 = 5;

/// Follows one front thing (an app or a site) and says when it is opened.
#[derive(Default)]
struct OpenTracker {
    last: Option<String>,
    left_at: Option<DateTime<Utc>>,
}

impl OpenTracker {
    /// `(opened, changed)` for this tick. A thing is opened when it differs from the last one or
    /// comes back after more than `AWAY_SECONDS`; it changed when the front thing differs.
    fn seen(&mut self, key: Option<&str>, now: DateTime<Utc>) -> (bool, bool) {
        let Some(key) = key else {
            let changed = self.last.is_some() && self.left_at.is_none();
            if changed {
                self.left_at = Some(now);
            }
            return (false, changed);
        };
        let same = self.last.as_deref() == Some(key);
        let away_long = self.left_at.is_some_and(|at| now.signed_duration_since(at).num_seconds() > AWAY_SECONDS);
        let changed = !same || self.left_at.is_some();
        self.last = Some(key.to_string());
        self.left_at = None;
        (!same || away_long, changed)
    }
}

fn app_name(bundle: &str) -> &str {
    bundle.rsplit('.').next().filter(|part| !part.is_empty()).unwrap_or(bundle)
}

fn file_time(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|meta| meta.modified()).ok()
}

pub struct UsageClock {
    usage_path: PathBuf,
    state: UsageStateFile,
    saved: UsageStateFile,
    loaded_at: Option<SystemTime>,
    started: bool,
    corrupt: bool,
    last_problem: Option<String>,
    days: DayStore,
    notices_shown: usize,
    credit: TickCredit,
    gate: WriteGate,
    apps: OpenTracker,
    sites: OpenTracker,
    enforced: HashSet<String>,
    force_state: bool,
    force_day: bool,
    /// True when the last `update` raised some rule's time used: the state then saves every 5 s.
    counting: bool,
    cap: u64,
    interval_ms: u64,
}

impl UsageClock {
    pub fn new(usage_path: &Path, interval_ms: u64) -> Self {
        UsageClock {
            usage_path: usage_path.to_path_buf(),
            state: UsageStateFile::default(),
            saved: UsageStateFile::default(),
            loaded_at: None,
            started: false,
            corrupt: false,
            last_problem: None,
            days: DayStore::new(days_dir(usage_path)),
            notices_shown: 0,
            credit: TickCredit::default(),
            gate: WriteGate::default(),
            apps: OpenTracker::default(),
            sites: OpenTracker::default(),
            enforced: HashSet::new(),
            force_state: false,
            force_day: false,
            counting: false,
            cap: cap_for(interval_ms, false),
            interval_ms,
        }
    }

    pub fn state(&self) -> &UsageStateFile {
        &self.state
    }

    /// Read `usage-state.json` again only when someone else changed it since we last read or wrote
    /// it. An unreadable file is reported once, the last good state stays, and nothing is saved over it.
    pub fn reload(&mut self, err: &mut dyn Write) {
        let seen = file_time(&self.usage_path);
        if self.started && seen == self.loaded_at {
            return;
        }
        self.started = true;
        self.loaded_at = seen;
        match load_usage_state(&self.usage_path) {
            Ok(loaded) => {
                self.state = loaded.clone();
                self.saved = loaded;
                self.corrupt = false;
                self.last_problem = None;
            }
            Err(problem) => {
                let message = problem.to_string();
                if self.last_problem.as_deref() != Some(message.as_str()) {
                    let _ = writeln!(err, "Usage state unreadable; using safe defaults: {}", message);
                    self.last_problem = Some(message);
                }
                self.corrupt = true;
            }
        }
    }

    /// Credit this tick to today's day file and set the tick cap. The site in the front browser comes
    /// from the daemon, and fills `activity.site` for the rules when nothing else named it. The
    /// rule counters use the same cap through `update`.
    pub fn record(
        &mut self,
        moment: &Moment,
        activity: &mut Option<ForegroundActivity>,
        locked: bool,
        stated_time: bool,
        err: &mut dyn Write,
    ) {
        let support = self.usage_path.parent().map(Path::to_path_buf).unwrap_or_default();
        let status = read_json::<GuardStatus>(&status_path(&support)).ok();
        self.record_with(moment, activity, locked, stated_time, status.as_ref(), fetch_domain, err);
    }

    /// `record` with the guard status and the daemon's site answer given. A front browser that
    /// the current status lists with no connected extension gets no site: the daemon's last page
    /// is old news then, and the daemon is not even asked.
    #[allow(clippy::too_many_arguments)]
    fn record_with(
        &mut self,
        moment: &Moment,
        activity: &mut Option<ForegroundActivity>,
        locked: bool,
        stated_time: bool,
        status: Option<&GuardStatus>,
        fetch: impl FnOnce() -> Option<String>,
        err: &mut dyn Write,
    ) {
        self.cap = cap_for(self.interval_ms, stated_time);
        let seconds = self.credit.credit(moment.utc, locked, self.cap);
        let bundle = activity.as_ref().and_then(|found| found.bundle_id.clone());
        let browser = bundle.as_deref().is_some_and(|id| fold_to_browser(id).is_some());
        let off = bundle.as_deref().and_then(fold_to_browser).is_some_and(|front| {
            let now_ms = moment.utc.timestamp_millis();
            status.is_some_and(|s| s.without_extension(now_ms).iter().any(|e| fold_to_browser(&e.bundle_id) == Some(front)))
        });
        let domain = if browser && !locked && !off { fetch() } else { None };
        if let (Some(found), Some(name)) = (activity.as_mut(), domain.as_ref()) {
            found.site.get_or_insert_with(|| name.clone());
        }
        let (app_opened, app_changed) = self.apps.seen(bundle.as_deref(), moment.utc);
        let (site_opened, site_changed) = self.sites.seen(domain.as_deref(), moment.utc);
        self.force_day |= app_changed || site_changed;
        if !locked && (bundle.is_some() && seconds > 0 || app_opened || site_opened) {
            let tick = DayTick {
                date: moment.utc.with_timezone(&moment.zone).date_naive(),
                unix: moment.utc.timestamp(),
                app: bundle.as_deref().map(|id| (id, app_name(id))),
                site: domain.as_deref(),
                seconds,
                app_opened,
                site_opened,
            };
            let _ = self.days.add(&tick);
            self.show_notices(err);
        }
    }

    /// Run the rule counters through `step`. A rule whose period changed is a rollover: the state
    /// is then written at once.
    pub fn update(&mut self, step: impl FnOnce(&mut UsageStateFile, u64)) {
        let before: HashMap<String, (String, u64)> =
            self.state.rules.iter().map(|(id, rule)| (id.clone(), (rule.period_key.clone(), rule.active_seconds))).collect();
        step(&mut self.state, self.cap);
        let rolled = self.state.rules.iter().any(|(id, rule)| before.get(id).is_some_and(|(key, _)| *key != rule.period_key));
        self.force_state |= rolled;
        self.counting = self.state.rules.iter().any(|(id, rule)| before.get(id).map_or(rule.active_seconds > 0, |(_, used)| rule.active_seconds > *used));
    }

    /// Note whether a usage-limited rule is enforced now. The tick it starts to be enforced is a
    /// limit trip, and the state is written at once.
    pub fn mark_enforced(&mut self, rule_id: &str, enforced: bool) {
        if enforced {
            self.force_state |= self.enforced.insert(rule_id.to_string());
        } else {
            self.enforced.remove(rule_id);
        }
    }

    /// Write what is due at the end of a tick.
    pub fn end_tick(&mut self, moment: &Moment, err: &mut dyn Write) {
        let now = moment.utc.timestamp();
        let dirty = self.state_dirty();
        let due = self.gate.state_due(now, dirty, self.force_state) || (self.counting && self.gate.live_state_due(now, dirty));
        if due && self.write_state(err) {
            self.gate.state_written(now);
        }
        if self.gate.day_due(now, self.days.is_dirty(), self.force_day) && self.write_day(err) {
            self.gate.day_written(now);
        }
        self.force_state = false;
        self.force_day = false;
    }

    /// The loop is stopping (a clean stop or SIGTERM): write everything that is still waiting.
    pub fn finish(&mut self, err: &mut dyn Write) {
        if self.state_dirty() {
            self.write_state(err);
        }
        self.write_day(err);
    }

    fn state_dirty(&self) -> bool {
        !self.corrupt && self.state != self.saved
    }

    fn write_state(&mut self, err: &mut dyn Write) -> bool {
        match save_usage_safe(&self.usage_path, &self.state) {
            Ok(()) => {
                self.saved = self.state.clone();
                self.loaded_at = file_time(&self.usage_path);
                true
            }
            Err(problem) => {
                let _ = writeln!(err, "Could not save usage state: {}", problem);
                false
            }
        }
    }

    fn write_day(&mut self, err: &mut dyn Write) -> bool {
        let saved = self.days.flush().is_ok();
        self.show_notices(err);
        saved
    }

    fn show_notices(&mut self, err: &mut dyn Write) {
        let notices = self.days.notices();
        for line in &notices[self.notices_shown.min(notices.len())..] {
            let _ = writeln!(err, "{line}");
        }
        self.notices_shown = notices.len();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use leko_core::enforcement::browser_guard::{BrowserProtection, BrowserStatusEntry};

    fn at(seconds: i64) -> DateTime<Utc> {
        Utc.timestamp_opt(1_800_000_000 + seconds, 0).unwrap()
    }

    #[test]
    fn opens_count_on_a_change_or_a_return_after_more_than_five_seconds() {
        let mut tracker = OpenTracker::default();
        assert_eq!(tracker.seen(Some("a.com"), at(0)), (true, true));
        assert_eq!(tracker.seen(Some("a.com"), at(1)), (false, false));
        assert_eq!(tracker.seen(None, at(2)), (false, true));
        assert_eq!(tracker.seen(Some("a.com"), at(5)), (false, true), "back after 3 s is the same visit");
        assert_eq!(tracker.seen(None, at(6)), (false, true));
        assert_eq!(tracker.seen(Some("a.com"), at(13)), (true, true), "back after 7 s is a new open");
        assert_eq!(tracker.seen(Some("b.com"), at(14)), (true, true));
    }

    fn vivaldi_status(protection: BrowserProtection, written_at_ms: i64) -> GuardStatus {
        let entry = BrowserStatusEntry {
            bundle_id: "com.vivaldi.Vivaldi".to_string(),
            name: "Vivaldi".to_string(),
            pid: 1,
            protection,
            heartbeat_age_ms: None,
            closing_in_s: None,
        };
        GuardStatus { written_at_ms, armed: true, browsers: vec![entry] }
    }

    /// Two ticks with Vivaldi in front and the daemon still naming a last page.
    fn two_ticks(status: Option<&GuardStatus>) -> (usize, usize) {
        let folder = std::env::temp_dir().join(format!("leko-tick-recorder-{}-{}", std::process::id(), status.map_or(0, |s| s.written_at_ms)));
        let mut clock = UsageClock::new(&folder.join("usage-state.json"), 1000);
        let mut err = Vec::new();
        for step in 0..2 {
            let moment = Moment { utc: at(step), zone: chrono_tz::UTC };
            let mut activity = Some(ForegroundActivity { bundle_id: Some("com.vivaldi.Vivaldi".to_string()), site: None, visible_apps: Vec::new() });
            clock.record_with(&moment, &mut activity, false, false, status, || Some("netflix.com".to_string()), &mut err);
        }
        let (_, day) = clock.days.current().expect("a day was credited");
        (day.apps.len(), day.sites.len())
    }

    #[test]
    fn a_browser_without_the_extension_gets_no_site_time() {
        let now_ms = at(1).timestamp_millis();
        let off = vivaldi_status(BrowserProtection::Unprotected, now_ms - 2_000);
        assert_eq!(two_ticks(Some(&off)), (1, 0), "no site while the extension is off");
        let old = vivaldi_status(BrowserProtection::Unprotected, now_ms - 60_000);
        assert_eq!(two_ticks(Some(&old)), (1, 1), "an old status makes no claim");
        let on = vivaldi_status(BrowserProtection::Protected, now_ms - 1_000);
        assert_eq!(two_ticks(Some(&on)), (1, 1), "a connected browser keeps its site time");
        assert_eq!(two_ticks(None), (1, 1), "no status keeps today's behaviour");
    }

    #[test]
    fn app_names_come_from_the_bundle_id() {
        assert_eq!(app_name("com.apple.Safari"), "Safari");
        assert_eq!(app_name("plain"), "plain");
    }
}
