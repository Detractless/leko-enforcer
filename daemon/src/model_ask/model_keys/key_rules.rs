//! What a key may look like before it goes anywhere. The key is later written inside a quoted
//! line for the Keychain program, so a character that could end the quote or start another
//! command is refused here, and nothing about the key is ever echoed back.

pub const MAX_KEY: usize = 1000;

/// Trims the key and returns it when it is one to 1000 printable ASCII characters with no space,
/// no double quote, no single quote and no backslash. `Err` carries no part of the key.
pub fn clean(raw: &str) -> Result<String, ()> {
    let key = raw.trim();
    let plain = |c: char| c.is_ascii_graphic() && !matches!(c, '"' | '\'' | '\\');
    if key.is_empty() || key.chars().count() > MAX_KEY || !key.chars().all(plain) { return Err(()); }
    Ok(key.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_trimmed_and_only_plain_ones_pass() {
        assert_eq!(clean("  sk-abc_123.DEF\n").unwrap(), "sk-abc_123.DEF");
        assert_eq!(clean(&"k".repeat(1000)).unwrap().len(), 1000);
        for bad in ["", "   ", "a b", "a\"b", "a'b", "a\\b", "a\nb", "k\u{e9}y", "a\tb"] {
            assert!(clean(bad).is_err(), "{bad:?}");
        }
        assert!(clean(&"k".repeat(1001)).is_err());
        assert!(clean("x\"; delete-generic-password -a y").is_err());
    }
}
