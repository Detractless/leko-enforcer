//! In-flight dedupe: one glide run at a time per (domain, exact_hash, rules_hash). The first
//! request leads; the same page arriving while it runs waits for the lead's result. A lead that
//! returns, fails or panics removes its key when dropped, and a lead that ends without a result
//! releases its waiters at once so they can run the page themselves.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::watch;

/// Longest a waiter waits for a lead before it runs the page itself.
pub const WAIT_LIMIT: Duration = Duration::from_secs(30);

/// The dedupe key: same domain, same model input and same rules.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FlightKey {
    pub domain: String,
    pub exact_hash: u64,
    pub rules_hash: u64,
}

type FlightMap<T> = Arc<Mutex<HashMap<FlightKey, watch::Receiver<Option<T>>>>>;

/// The keys being worked on now.
pub struct InFlight<T> {
    map: FlightMap<T>,
}

/// What `join` hands back: lead the work, or wait for the lead.
pub enum Flight<T> {
    Lead(Lead<T>),
    Wait(watch::Receiver<Option<T>>),
}

/// How a wait ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Waited<T> {
    /// The lead shared its result.
    Done(T),
    /// The lead ended with no result (failed, not cacheable, or panicked).
    Released,
    /// The lead took longer than the limit.
    TimedOut,
}

/// The right to run one key. Dropping it removes the key and releases any waiters.
pub struct Lead<T> {
    key: FlightKey,
    map: FlightMap<T>,
    sender: watch::Sender<Option<T>>,
}

impl<T> Default for InFlight<T> {
    fn default() -> Self {
        Self { map: Arc::new(Mutex::new(HashMap::new())) }
    }
}

impl<T: Clone> InFlight<T> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Lead `key` when nobody runs it, else wait for the one who does.
    pub fn join(&self, key: FlightKey) -> Flight<T> {
        let mut map = self.map.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(rx) = map.get(&key) {
            return Flight::Wait(rx.clone());
        }
        let (sender, rx) = watch::channel(None);
        map.insert(key.clone(), rx);
        Flight::Lead(Lead { key, map: Arc::clone(&self.map), sender })
    }

    /// Keys running now.
    pub fn len(&self) -> usize {
        self.map.lock().unwrap_or_else(|p| p.into_inner()).len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl<T> Lead<T> {
    /// Share `value` with every waiter, then remove the key.
    pub fn finish(self, value: T) {
        let _ = self.sender.send(Some(value));
    }
}

impl<T> Drop for Lead<T> {
    fn drop(&mut self) {
        self.map.lock().unwrap_or_else(|p| p.into_inner()).remove(&self.key);
    }
}

/// Wait for the lead's result for at most `limit`.
pub async fn wait_for<T: Clone>(mut rx: watch::Receiver<Option<T>>, limit: Duration) -> Waited<T> {
    let wait = async {
        loop {
            if let Some(value) = rx.borrow_and_update().clone() {
                return Waited::Done(value);
            }
            if rx.changed().await.is_err() {
                return rx.borrow().clone().map_or(Waited::Released, Waited::Done);
            }
        }
    };
    tokio::time::timeout(limit, wait).await.unwrap_or(Waited::TimedOut)
}
