//! One failure of the helper: a short code the bar reads, a plain line for the error output and,
//! for an unknown model name, up to three close names. Nothing here can hold a key.

#[derive(Debug, Clone)]
pub struct Fail {
    pub why: &'static str,
    pub line: String,
    pub close: Vec<String>,
    /// The size of the real model file a refusal is about, when one is known.
    pub bytes: Option<u64>,
}

impl Fail {
    pub fn new(why: &'static str, line: &str) -> Fail { Fail { why, line: line.to_string(), close: Vec::new(), bytes: None } }

    pub fn with_bytes(mut self, bytes: Option<u64>) -> Fail {
        self.bytes = bytes;
        self
    }

    pub fn with_close(mut self, names: Vec<String>) -> Fail {
        self.close = names.into_iter().take(3).collect();
        self
    }
}
