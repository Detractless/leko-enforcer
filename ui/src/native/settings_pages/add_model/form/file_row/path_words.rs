//! The tidy of a typed or pasted model path at Add: the spaces around it are cut, one pair of
//! matching quote marks is taken off, and "~/" at its start becomes the home folder. A path that
//! then does not start with "/" is refused. The disk is never looked at here: only the helper
//! program decides whether the file is a model.

/// The path to send, or none when it does not start with "/" (so nothing is sent). `home` is the
/// user's home folder; a missing or odd one leaves "~/" as it is, which is then refused.
pub fn tidy(typed: &str, home: &str) -> Option<String> {
    let trimmed = typed.trim();
    let bare = ['\'', '"'].iter().find_map(|q| trimmed.strip_prefix(*q).and_then(|r| r.strip_suffix(*q))).unwrap_or(trimmed);
    let home = home.trim_end_matches('/');
    let full = match bare.strip_prefix("~/") {
        Some(rest) if home.starts_with('/') => format!("{home}/{rest}"),
        _ => bare.to_string(),
    };
    full.starts_with('/').then_some(full)
}

/// The home folder the app runs in.
pub fn home_folder() -> String { std::env::var("HOME").unwrap_or_default() }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_path_is_trimmed_unquoted_and_its_tilde_becomes_the_home_folder() {
        let home = "/Users/made-up";
        // The ends are trimmed; one pair of matching quote marks goes; the inside is left as typed.
        for (typed, want) in [
            ("/data/a.gguf", "/data/a.gguf"),
            ("  /data/a.gguf \n", "/data/a.gguf"),
            ("\"/data/my models/a.gguf\"", "/data/my models/a.gguf"),
            ("'/data/my models/a.gguf'", "/data/my models/a.gguf"),
            ("  '/data/a.gguf'  ", "/data/a.gguf"),
            ("/data/it's.gguf", "/data/it's.gguf"),
            ("/data/a.gguf'x", "/data/a.gguf'x"),
            ("~/models/a.gguf", "/Users/made-up/models/a.gguf"),
            ("\"~/my models/a.gguf\"", "/Users/made-up/my models/a.gguf"),
        ] { assert_eq!(tidy(typed, home).as_deref(), Some(want), "{typed:?}"); }
        assert_eq!(tidy("~/a.gguf", "/Users/made-up/").as_deref(), Some("/Users/made-up/a.gguf"), "no double slash");
        // Anything that does not start with / is refused: a relative path, a lone quote, another user's folder, nothing at all.
        // Only one pair goes, and mismatched marks stay (so the path then starts with a quote and is refused).
        for bad in ["models/a.gguf", "./a.gguf", "\"/data/a.gguf", "\"/data/a.gguf'", "''/data/a.gguf''", "~", "~made-up/a.gguf", "", "   ", "''", "\"a\"", "file:///data/a.gguf"] {
            assert_eq!(tidy(bad, home), None, "{bad:?}");
        }
        // With no usable home folder, "~/" stays and is refused.
        for none in ["", "relative", "~"] { assert_eq!(tidy("~/a.gguf", none), None, "home {none:?}"); }
    }
}
