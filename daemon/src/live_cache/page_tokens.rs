//! Token sketches for near-match lookups. A word is a run of letters or digits, lowercased; any
//! word that holds a digit (numbers, prices, clock times, dates) is dropped, so a page that only
//! changed its timestamps still matches. A sketch keeps the k smallest FNV-1a hashes of the
//! distinct words, sorted, so two sketches give a Jaccard estimate in one merge walk. When both
//! pages have at most k distinct words the estimate is the exact Jaccard index.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

/// Most body word hashes kept per page.
pub const BODY_SKETCH: usize = 300;
/// Most title word hashes kept per page.
pub const TITLE_SKETCH: usize = 32;

const FNV_OFFSET: u32 = 0x811c_9dc5;
const FNV_PRIME: u32 = 0x0100_0193;

/// The k smallest word hashes of one text, sorted and distinct. Stored without spare capacity.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sketch {
    hashes: Box<[u32]>,
}

impl Sketch {
    /// Sketch `text`, keeping at most `k` hashes.
    pub fn of(text: &str, k: usize) -> Self {
        let mut hashes = Vec::new();
        let mut hash = FNV_OFFSET;
        let (mut in_word, mut has_digit) = (false, false);
        fn end_word(hash: u32, in_word: bool, has_digit: bool, hashes: &mut Vec<u32>) {
            if in_word && !has_digit {
                hashes.push(hash);
            }
        }
        for c in text.chars() {
            if !c.is_alphanumeric() {
                end_word(hash, in_word, has_digit, &mut hashes);
                (hash, in_word, has_digit) = (FNV_OFFSET, false, false);
                continue;
            }
            in_word = true;
            has_digit |= c.is_numeric();
            for lower in c.to_lowercase() {
                let mut buf = [0u8; 4];
                for &byte in lower.encode_utf8(&mut buf).as_bytes() {
                    hash = (hash ^ u32::from(byte)).wrapping_mul(FNV_PRIME);
                }
            }
        }
        end_word(hash, in_word, has_digit, &mut hashes);
        hashes.sort_unstable();
        hashes.dedup();
        hashes.truncate(k);
        Self { hashes: hashes.into_boxed_slice() }
    }

    pub fn len(&self) -> usize {
        self.hashes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.hashes.is_empty()
    }

    /// Heap bytes this sketch holds.
    pub fn heap_bytes(&self) -> usize {
        std::mem::size_of_val(&*self.hashes)
    }
}

/// Bottom-k Jaccard estimate over the `k` smallest hashes of the union. An empty side gives 0.0,
/// never 1.0, so pages with no countable words only ever match through the exact hash.
pub fn jaccard(a: &Sketch, b: &Sketch, k: usize) -> f64 {
    let (a, b) = (&a.hashes, &b.hashes);
    if a.is_empty() || b.is_empty() || k == 0 {
        return 0.0;
    }
    let (mut i, mut j, mut union, mut both) = (0usize, 0usize, 0usize, 0usize);
    while union < k && (i < a.len() || j < b.len()) {
        match (a.get(i), b.get(j)) {
            (Some(x), Some(y)) if x == y => {
                both += 1;
                i += 1;
                j += 1;
            }
            (Some(x), Some(y)) if x < y => i += 1,
            (Some(_), Some(_)) | (None, Some(_)) => j += 1,
            (Some(_), None) => i += 1,
            (None, None) => break,
        }
        union += 1;
    }
    both as f64 / union as f64
}

/// Hash of the whole text glide scores; equal hashes mean the same model input.
pub fn exact_hash(text: &str) -> u64 {
    let mut h = DefaultHasher::new();
    text.hash(&mut h);
    h.finish()
}
