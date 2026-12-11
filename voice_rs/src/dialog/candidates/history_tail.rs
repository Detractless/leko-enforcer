//! The daemon's page log, read only: the last 64 KB of `evaluations.jsonl` turned into page rows.
//! The path rule is the cli's: `$WAE_RUNTIME_DIR/evaluations.jsonl`, else the daemon's default
//! runtime folder. Nothing here writes, and nothing reads more than the tail.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use serde_json::Value;

/// The most bytes ever read from the end of the log.
pub const TAIL_BYTES: u64 = 64 * 1024;

/// How many of the newest rows count as recent.
pub const RECENT_ROWS: usize = 200;

/// One checked page: its domain and whether it is a normal web page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub domain: String,
    pub web: bool,
}

/// Where the daemon keeps its log.
pub fn log_path() -> PathBuf {
    let dir = std::env::var_os("WAE_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("data/runtime"));
    dir.join("evaluations.jsonl")
}

/// The last 64 KB of the file as text, cut at a whole line, with how many bytes were read.
/// None when the file is missing or cannot be read.
pub fn read_tail(path: &Path) -> Option<(String, u64)> {
    let mut file = File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    let start = len.saturating_sub(TAIL_BYTES);
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut bytes = Vec::new();
    file.take(TAIL_BYTES).read_to_end(&mut bytes).ok()?;
    let read = bytes.len() as u64;
    let mut text = String::from_utf8_lossy(&bytes).into_owned();
    if start > 0 {
        // The first line may be cut in half; drop it.
        text = text.split_once('\n').map(|(_, rest)| rest.to_string()).unwrap_or_default();
    }
    Some((text, read))
}

/// True for the loopback names that are never a site to block.
fn is_local(domain: &str) -> bool {
    domain == "localhost" || domain.ends_with(".localhost") || domain == "127.0.0.1" || domain == "::1" || domain == "[::1]"
}

fn row_of(line: &str) -> Option<Row> {
    let value: Value = serde_json::from_str(line.trim()).ok()?;
    let domain = value.get("domain")?.as_str()?.trim().to_lowercase();
    let domain = domain.strip_prefix("www.").unwrap_or(&domain).to_string();
    let url = value.get("url").and_then(Value::as_str).unwrap_or("http://").trim().to_lowercase();
    let scheme_ok = url.starts_with("http://") || url.starts_with("https://");
    let web = scheme_ok && domain.contains('.') && !is_local(&domain) && !domain.contains(char::is_whitespace);
    Some(Row { domain, web })
}

/// The rows of `text`, oldest first. A line that is not a row is skipped.
pub fn rows(text: &str) -> Vec<Row> {
    text.lines().filter_map(row_of).collect()
}

/// The newest `RECENT_ROWS` rows of the log at `path`, oldest first; none when it cannot be read.
pub fn recent(path: &Path) -> Vec<Row> {
    let Some((text, _)) = read_tail(path) else { return Vec::new() };
    let mut all = rows(&text);
    let skip = all.len().saturating_sub(RECENT_ROWS);
    all.drain(..skip);
    all
}
