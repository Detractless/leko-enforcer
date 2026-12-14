//! The content-aware verdict cache. Each domain keeps up to 8 recent pages and the cache keeps
//! up to 512 domains, both least recently used out, each entry for at most 1 h. A hit needs the
//! same domain and rules_hash, then either the same exact_hash or a near match: title Jaccard at
//! least 0.75 and body Jaccard at least 0.78 on words with no digits. Only ALLOW and BLOCK are kept.

pub mod in_flight;
pub mod page_tokens;
pub mod usage_log;

use std::collections::HashMap;
use std::time::{Duration, Instant};

use in_flight::FlightKey;
use page_tokens::{exact_hash, jaccard, Sketch, BODY_SKETCH, TITLE_SKETCH};

pub const CACHE_DOMAINS: usize = 512;
pub const SLOTS_PER_DOMAIN: usize = 8;
pub const CACHE_TTL: Duration = Duration::from_secs(3600);
pub const TITLE_MIN_JACCARD: f64 = 0.75;
pub const BODY_MIN_JACCARD: f64 = 0.78;

/// What the cache knows about one page before any glide call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageKey {
    pub domain: String,
    pub rules_hash: u64,
    pub exact_hash: u64,
    pub title: Sketch,
    pub body: Sketch,
}

impl PageKey {
    /// `body` is the exact text glide scores; `title` is the page title.
    pub fn new(domain: &str, title: &str, body: &str, rules_hash: u64) -> Self {
        Self {
            domain: domain.to_string(),
            rules_hash,
            exact_hash: exact_hash(body),
            title: Sketch::of(title, TITLE_SKETCH),
            body: Sketch::of(body, BODY_SKETCH),
        }
    }

    pub fn flight_key(&self) -> FlightKey {
        FlightKey { domain: self.domain.clone(), exact_hash: self.exact_hash, rules_hash: self.rules_hash }
    }
}

/// A stored verdict. Only ALLOW and BLOCK can be built.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CachedVerdict {
    pub block: bool,
    pub policy_triggered: Option<String>,
}

impl CachedVerdict {
    /// `None` for anything but ALLOW or BLOCK (PENDING included).
    pub fn from_verdict(verdict: &str, policy_triggered: Option<String>) -> Option<Self> {
        match verdict {
            "ALLOW" => Some(Self { block: false, policy_triggered: None }),
            "BLOCK" => Some(Self { block: true, policy_triggered }),
            _ => None,
        }
    }

    pub fn verdict(&self) -> &'static str {
        if self.block { "BLOCK" } else { "ALLOW" }
    }
}

/// How a lookup matched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitKind {
    Exact,
    Near,
}

struct Slot {
    rules_hash: u64,
    exact_hash: u64,
    title: Sketch,
    body: Sketch,
    stored_at: Instant,
    used: u64,
    verdict: CachedVerdict,
}

struct DomainSlots {
    used: u64,
    slots: Vec<Slot>,
}

/// Bounded LRU of page verdicts per domain.
#[derive(Default)]
pub struct VerdictCache {
    domains: HashMap<String, DomainSlots>,
    tick: u64,
}

fn fresh(slot: &Slot, now: Instant) -> bool {
    now.saturating_duration_since(slot.stored_at) < CACHE_TTL
}

impl VerdictCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn domain_count(&self) -> usize {
        self.domains.len()
    }

    pub fn slot_count(&self) -> usize {
        self.domains.values().map(|d| d.slots.len()).sum()
    }

    pub fn lookup(&mut self, key: &PageKey) -> Option<(CachedVerdict, HitKind)> {
        self.lookup_at(key, Instant::now())
    }

    /// A stored verdict for this page, judged at `now`. Expired entries are dropped on the way.
    pub fn lookup_at(&mut self, key: &PageKey, now: Instant) -> Option<(CachedVerdict, HitKind)> {
        let entry = self.domains.get_mut(&key.domain)?;
        entry.slots.retain(|slot| fresh(slot, now));
        if entry.slots.is_empty() {
            self.domains.remove(&key.domain);
            return None;
        }
        let exact = entry.slots.iter().position(|s| s.rules_hash == key.rules_hash && s.exact_hash == key.exact_hash);
        let (at, kind) = match exact {
            Some(at) => (at, HitKind::Exact),
            None => {
                let mut best: Option<(usize, f64)> = None;
                for (at, slot) in entry.slots.iter().enumerate().filter(|(_, s)| s.rules_hash == key.rules_hash) {
                    if jaccard(&slot.title, &key.title, TITLE_SKETCH) < TITLE_MIN_JACCARD {
                        continue;
                    }
                    let body = jaccard(&slot.body, &key.body, BODY_SKETCH);
                    if body >= BODY_MIN_JACCARD && best.map_or(true, |(_, b)| body > b) {
                        best = Some((at, body));
                    }
                }
                (best?.0, HitKind::Near)
            }
        };
        self.tick += 1;
        entry.used = self.tick;
        let slot = &mut entry.slots[at];
        slot.used = self.tick;
        Some((slot.verdict.clone(), kind))
    }

    pub fn insert(&mut self, key: &PageKey, verdict: &str, policy_triggered: Option<String>) -> bool {
        self.insert_at(key, verdict, policy_triggered, Instant::now())
    }

    /// Store a verdict for this page. Returns false, storing nothing, for anything but ALLOW or BLOCK.
    pub fn insert_at(&mut self, key: &PageKey, verdict: &str, policy_triggered: Option<String>, now: Instant) -> bool {
        let Some(verdict) = CachedVerdict::from_verdict(verdict, policy_triggered) else { return false };
        self.tick += 1;
        let tick = self.tick;
        if !self.domains.contains_key(&key.domain) && self.domains.len() >= CACHE_DOMAINS {
            self.evict_domain(now);
        }
        let entry = self
            .domains
            .entry(key.domain.clone())
            .or_insert_with(|| DomainSlots { used: tick, slots: Vec::with_capacity(SLOTS_PER_DOMAIN) });
        entry.used = tick;
        entry.slots.retain(|slot| fresh(slot, now) && !(slot.rules_hash == key.rules_hash && slot.exact_hash == key.exact_hash));
        if entry.slots.len() >= SLOTS_PER_DOMAIN {
            if let Some(oldest) = (0..entry.slots.len()).min_by_key(|&at| entry.slots[at].used) {
                entry.slots.swap_remove(oldest);
            }
        }
        entry.slots.push(Slot {
            rules_hash: key.rules_hash,
            exact_hash: key.exact_hash,
            title: key.title.clone(),
            body: key.body.clone(),
            stored_at: now,
            used: tick,
            verdict,
        });
        true
    }

    /// Drop a domain with no fresh entries, else the least recently used domain.
    fn evict_domain(&mut self, now: Instant) {
        let stale = self.domains.iter().find(|(_, d)| !d.slots.iter().any(|s| fresh(s, now))).map(|(name, _)| name.clone());
        let victim = stale.or_else(|| self.domains.iter().min_by_key(|(_, d)| d.used).map(|(name, _)| name.clone()));
        if let Some(name) = victim {
            self.domains.remove(&name);
        }
    }
}
