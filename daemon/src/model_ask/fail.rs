//! One failure of the helper: a short code the bar reads, a plain line for the error output and,
//! for an unknown model name, up to three close names. Nothing here can hold a key.

#[derive(Debug, Clone)]
pub struct Fail {
    pub why: &'static str,
    pub line: String,
    pub close: Vec<String>,
}

impl Fail {
    pub fn new(why: &'static str, line: &str) -> Fail { Fail { why, line: line.to_string(), close: Vec::new() } }

    pub fn with_close(mut self, names: Vec<String>) -> Fail {
        self.close = names.into_iter().take(3).collect();
        self
    }
}
