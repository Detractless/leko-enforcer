//! Which line of a list Maeve says next. Tests and any code that never asked for a launch offset
//! step through a list in order from its first line, one count per thread. The live program calls
//! `start_launch_rotation` once, after which every key starts at its own per-launch offset and
//! all threads share the counts. Either way a key never gives the same line twice in a row.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Mutex;

/// The counts of one rotation: how many times each key was said and the line it gave last.
#[derive(Debug, Default)]
pub struct Rotation {
    seed: Option<u64>,
    said: HashMap<String, usize>,
    last: HashMap<String, usize>,
}

impl Rotation {
    /// A rotation that starts every key at its own offset made from `seed`.
    pub fn launched(seed: u64) -> Rotation {
        Rotation { seed: Some(seed), ..Rotation::default() }
    }

    /// The index of the line to say now for `key`, a list of `len` lines.
    pub fn next(&mut self, key: &str, len: usize) -> usize {
        if len <= 1 {
            return 0;
        }
        let start = self.seed.map_or(0, |seed| offset(seed, key));
        let count = self.said.entry(key.to_string()).or_insert(0);
        let mut index = (start + *count) % len;
        *count += 1;
        // A list that was edited between turns can land on the last line again: step past it.
        if self.last.get(key) == Some(&index) {
            index = (index + 1) % len;
            *count += 1;
        }
        self.last.insert(key.to_string(), index);
        index
    }
}

/// A steady number for a key and a seed: FNV-1a over the key, plus the seed.
fn offset(seed: u64, key: &str) -> usize {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in key.bytes() {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    }
    (hash.wrapping_add(seed) >> 3) as usize
}

thread_local! {
    static LOCAL: RefCell<Rotation> = RefCell::new(Rotation::default());
}

static LAUNCH: Mutex<Option<Rotation>> = Mutex::new(None);

/// The live program calls this once at start. Every key then starts at its own offset.
pub fn start_launch_rotation() {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
    start_launch_rotation_at(nanos ^ u64::from(std::process::id()).rotate_left(32));
}

/// Same as `start_launch_rotation` with a chosen seed.
pub fn start_launch_rotation_at(seed: u64) {
    if let Ok(mut launch) = LAUNCH.lock() {
        *launch = Some(Rotation::launched(seed));
    }
}

/// Goes back to the in order rotation of tests.
pub fn stop_launch_rotation() {
    if let Ok(mut launch) = LAUNCH.lock() {
        *launch = None;
    }
}

/// The index of the line to say now for `key`, a list of `len` lines.
pub fn next_index(key: &str, len: usize) -> usize {
    if let Ok(mut launch) = LAUNCH.lock() {
        if let Some(rotation) = launch.as_mut() {
            return rotation.next(key, len);
        }
    }
    LOCAL.with(|local| local.borrow_mut().next(key, len))
}
