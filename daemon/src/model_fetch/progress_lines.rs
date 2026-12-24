//! What the worker says: JSON progress lines on stdout, one plain line on stderr for an error,
//! and the exit code of each way to end.

/// Every way the worker can end other than ready.
#[derive(Debug)]
pub enum Fail {
    Usage(String),
    NoSpace(String),
    Network(String),
    Check(String),
    Stopped,
}

impl Fail {
    pub fn code(&self) -> i32 {
        match self { Fail::Usage(_) => 2, Fail::NoSpace(_) => 3, Fail::Network(_) => 4, Fail::Check(_) => 5, Fail::Stopped => 6 }
    }

    pub fn line(&self) -> String {
        match self {
            Fail::Usage(m) | Fail::NoSpace(m) | Fail::Network(m) | Fail::Check(m) => m.clone(),
            Fail::Stopped => "stopped".to_string(),
        }
    }
}

/// Prints a progress line when the whole percent changes.
pub struct Progress {
    id: String,
    total: u64,
    last: i64,
}

impl Progress {
    pub fn new(id: &str, total: u64) -> Progress { Progress { id: id.to_string(), total, last: -1 } }

    /// `done` is the bytes in place so far, over all files.
    pub fn report(&mut self, done: u64) {
        let percent = if self.total == 0 { 100 } else { (done.min(self.total) * 100 / self.total) as i64 };
        if percent == self.last { return; }
        self.last = percent;
        println!("{}", serde_json::json!({ "id": self.id, "percent": percent, "done": done, "total": self.total }));
    }
}
