//! The live rules file, read only. Each evaluate stats it and reparses it through core's store
//! loader when its mtime or size changed, so an edit counts on the very next page with no
//! restart. A missing file means no rules. A file that fails to load keeps the last good rules
//! and logs one line per bad version. The pass state file next to it is read the same way.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use chrono::{DateTime, Utc};
use leko_core::clock::Moment;
use leko_core::domain::decision::decide_tracked;
use leko_core::domain::{PassState, UsageState};
use leko_core::models::{policy_pack, Target};
use leko_core::services::{domain_state, load_pass_state, pass_state_path, PassStateFile};
use leko_core::store::{load as load_store, NativeStore};

use super::RuleToScore;
use crate::site_routes::section_match::{is_section_entry, SectionRule};

/// A file's mtime and size. `None` in its place means the file is missing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stamp {
    modified: Option<SystemTime>,
    len: u64,
}

fn stamp_of(path: &Path) -> Option<Stamp> {
    std::fs::metadata(path).ok().map(|meta| Stamp { modified: meta.modified().ok(), len: meta.len() })
}

/// The last good copy of one file and the stamp it was last tried at.
struct Tracked<T> {
    tried: Option<Option<Stamp>>,
    good: T,
    empty: fn() -> T,
}

impl<T> Tracked<T> {
    fn new(empty: fn() -> T) -> Self {
        Self { tried: None, good: empty(), empty }
    }

    /// Reload when the stamp moved. Returns the load error text when the new version is bad.
    fn refresh<E: std::fmt::Display>(&mut self, path: &Path, load: impl Fn(&Path) -> Result<T, E>) -> Option<String> {
        let now = stamp_of(path);
        if self.tried == Some(now) {
            return None;
        }
        self.tried = Some(now);
        if now.is_none() {
            self.good = (self.empty)();
            return None;
        }
        match load(path) {
            Ok(value) => {
                self.good = value;
                None
            }
            Err(error) => Some(error.to_string()),
        }
    }
}

/// What is on right now: custom website rules in file order and policy pack ids, sorted.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ActiveRules {
    pub rules: Vec<RuleToScore>,
    pub packs: Vec<String>,
    /// `rule_id@earned_at` for each rule an earned pass lifts right now. It goes into the
    /// verdict cache key, so a pass starting or ending never reuses a verdict from before.
    pub lifted: Vec<String>,
    /// Section entries of enforced specific-websites rules, checked per page before GLiDE.
    pub sections: Vec<SectionRule>,
}

struct FileState {
    store: Tracked<NativeStore>,
    passes: Tracked<PassStateFile>,
    warnings: u64,
}

/// Reads the live rules file for the daemon. Never writes it.
pub struct RulesFile {
    path: Option<PathBuf>,
    zone: chrono_tz::Tz,
    state: Mutex<FileState>,
}

/// `LEKO_ZONE` when it names a time zone, else UTC (the app enforcer judges schedules in UTC).
pub fn zone_from_env() -> chrono_tz::Tz {
    std::env::var("LEKO_ZONE").ok().and_then(|name| name.trim().parse().ok()).unwrap_or(chrono_tz::UTC)
}

impl RulesFile {
    /// `path: None` means no rules file at all.
    pub fn new(path: Option<PathBuf>, zone: chrono_tz::Tz) -> Self {
        let state = FileState { store: Tracked::new(NativeStore::empty), passes: Tracked::new(PassStateFile::default), warnings: 0 };
        Self { path, zone, state: Mutex::new(state) }
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// How many bad file versions were logged so far.
    pub fn warnings(&self) -> u64 {
        self.state.lock().unwrap_or_else(|p| p.into_inner()).warnings
    }

    /// How many rules of any kind the last good rules file held.
    pub fn loaded_rule_count(&self) -> usize {
        self.state.lock().unwrap_or_else(|p| p.into_inner()).store.good.rules.len()
    }

    /// The custom website rules that are on right now, in file order.
    pub fn active_rules(&self, now: DateTime<Utc>) -> Vec<RuleToScore> {
        self.active(now).rules
    }

    /// The custom website rules and the policy packs that are on right now: enabled, inside
    /// their schedule and with no pass active, judged by core's `decide_tracked`. Rules keep file
    /// order; pack ids are sorted, so the glide request and the cache key do not depend on order.
    pub fn active(&self, now: DateTime<Utc>) -> ActiveRules {
        let Some(path) = self.path.as_deref() else { return ActiveRules::default() };
        let mut state = self.state.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(error) = state.store.refresh(path, load_store) {
            state.warnings += 1;
            eprintln!("leko-daemon: rules file {} did not load, keeping the last good rules: {error}", path.display());
        }
        let pass_path = pass_state_path(path);
        if let Some(error) = state.passes.refresh(&pass_path, load_pass_state) {
            state.warnings += 1;
            eprintln!("leko-daemon: pass state {} did not load, keeping the last good passes: {error}", pass_path.display());
        }
        let moment = Moment { utc: now, zone: self.zone };
        let usage = UsageState { period_key: String::new(), used_minutes: 0, sessions: 0 };
        let mut active = ActiveRules::default();
        let no_pass = PassState { earned_at: None, used_in_window: 0, window_key: String::new() };
        for rule in &state.store.good.rules {
            let pass = domain_state(&state.passes.good, &rule.id);
            let on = || decide_tracked(rule, &moment, &usage, false, &pass).enforced;
            if let Some(earned) = pass.earned_at.as_deref() {
                if !on() && decide_tracked(rule, &moment, &usage, false, &no_pass).enforced {
                    active.lifted.push(format!("{}@{}", rule.id, earned));
                }
            }
            if let Target::SpecificWebsites { sites } = &rule.target {
                if on() {
                    let entries = sites.iter().filter(|site| is_section_entry(site));
                    active.sections.extend(entries.map(|entry| SectionRule {
                        rule_id: rule.id.clone(),
                        rule_name: rule.name.clone(),
                        entry: entry.clone(),
                    }));
                }
                continue;
            }
            if let Target::TopicDetectedWebsites { topics, policy_packs } = &rule.target {
                // Pack ids outside the catalog are skipped, so a hand-edited or future id never
                // reaches glide, which refuses unknown packs.
                let known = policy_packs.iter().filter(|id| policy_pack(id).is_some());
                let fresh: Vec<&String> = known.filter(|id| !active.packs.contains(id)).collect();
                if topics.is_empty() && !fresh.is_empty() && on() {
                    active.packs.extend(fresh.into_iter().cloned());
                }
                continue;
            }
            let Target::CustomWebsiteRule { text, yes_description, no_description } = &rule.target else { continue };
            if on() {
                active.rules.push(RuleToScore {
                    text: text.clone(),
                    yes_description: yes_description.clone(),
                    no_description: no_description.clone(),
                    threshold: None,
                });
            }
        }
        active.packs.sort();
        active
    }
}
