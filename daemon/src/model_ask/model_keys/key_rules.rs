//! What a key may look like before it goes anywhere. The key reaches the Keychain program as hex
//! (see `key_store.rs`), so a space, quote or backslash cannot break its line; only characters
//! outside printable ASCII are refused. Nothing about the key is ever echoed back.

pub const MAX_KEY: usize = 1000;
/// The one plain line for a refused key.
pub const REFUSED: &str = "A key has only plain letters, numbers and signs";

/// Trims the key's ends and returns it when it is one to 1000 printable ASCII characters (a space,
/// quote or backslash inside is fine). `Err` is the plain line and carries no part of the key.
pub fn clean(raw: &str) -> Result<String, &'static str> {
    let key = raw.trim();
    if key.is_empty() || key.chars().count() > MAX_KEY || !key.chars().all(|c| (' '..='~').contains(&c)) { return Err(REFUSED); }
    Ok(key.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_trimmed_and_only_plain_ones_pass() {
        assert_eq!(clean("  sk-abc_123.DEF\n").unwrap(), "sk-abc_123.DEF");
        assert_eq!(clean(&"k".repeat(1000)).unwrap().len(), 1000);
        for bad in ["", "   ", "a\nb", "k\u{e9}y", "a\tb"] {
            assert_eq!(clean(bad), Err("A key has only plain letters, numbers and signs"), "{bad:?}");
        }
        assert!(clean(&"k".repeat(1001)).is_err());
        for odd in ["a b", "a\"b", "a'b", "a\\b", "x\"; delete-generic-password -a y"] {
            assert_eq!(clean(odd).unwrap(), odd, "{odd:?} is kept as typed");
        }
    }
}
