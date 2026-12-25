//! The standard input as text, read up to a cap.

use std::io::Read;

use crate::fail::Fail;

/// Reads at most `cap` bytes; more than that is refused, not cut, so a half prompt is never sent.
pub fn read_capped(cap: usize) -> Result<String, Fail> {
    let mut bytes = Vec::new();
    let got = std::io::stdin().lock().take(cap as u64 + 1).read_to_end(&mut bytes);
    if got.is_err() || bytes.len() > cap { return Err(Fail::new("bad_request", "the input is too long")); }
    String::from_utf8(bytes).map_err(|_| Fail::new("bad_request", "the input is not text"))
}
