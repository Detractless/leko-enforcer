//! Fetches one file into the side folder: resumes with a Range request, cuts off a reply that
//! is longer than the list says, and checks the size and SHA-256 at the end.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;
use std::time::Duration;

use sha2::{Digest, Sha256};

use super::progress_lines::Fail;
use super::web_client::STALL_SECS;

pub fn sha256_of(path: &Path) -> std::io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    std::io::copy(&mut file, &mut hasher)?;
    Ok(hasher.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// True when the file is already whole and its checksum matches.
pub fn is_complete(path: &Path, bytes: u64, sha256: &str) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.len() == bytes) && sha256_of(path).is_ok_and(|s| s == sha256)
}

fn stalled() -> Fail { Fail::Network(format!("the server sent nothing for {STALL_SECS} seconds")) }

/// Brings `dest` to exactly `bytes` bytes with the right checksum. `on_bytes` gets each new
/// amount of bytes now in the file.
pub async fn fetch(client: &reqwest::Client, url: &str, dest: &Path, bytes: u64, sha256: &str, mut on_bytes: impl FnMut(u64)) -> Result<(), Fail> {
    let io = |e: std::io::Error| Fail::Check(format!("cannot write {}: {e}", dest.display()));
    if is_complete(dest, bytes, sha256) { on_bytes(bytes); return Ok(()); }
    let mut have = std::fs::metadata(dest).map(|m| m.len()).unwrap_or(0);
    if have >= bytes { std::fs::remove_file(dest).map_err(io)?; have = 0; }
    let wait = Duration::from_secs(STALL_SECS);
    let mut request = client.get(url);
    if have > 0 { request = request.header("Range", format!("bytes={have}-")); }
    let mut response = tokio::time::timeout(wait, request.send()).await.map_err(|_| stalled())?
        .map_err(|e| Fail::Network(format!("cannot reach the server: {e}")))?;
    let status = response.status();
    if status.is_server_error() { return Err(Fail::Network(format!("the server answered {status}"))); }
    if !status.is_success() { return Err(Fail::Check(format!("the server answered {status}"))); }
    // A server that ignores the Range request sends the whole file: start from zero.
    let mut file = if have > 0 && status.as_u16() == 206 {
        OpenOptions::new().append(true).open(dest).map_err(io)?
    } else {
        have = 0;
        std::fs::File::create(dest).map_err(io)?
    };
    on_bytes(have);
    loop {
        let chunk = tokio::time::timeout(wait, response.chunk()).await.map_err(|_| stalled())?
            .map_err(|e| Fail::Network(format!("the download broke off: {e}")))?;
        let Some(chunk) = chunk else { break };
        if have + chunk.len() as u64 > bytes {
            drop(file);
            let _ = std::fs::remove_file(dest);
            return Err(Fail::Check(format!("{} is longer than the list says", dest.display())));
        }
        file.write_all(&chunk).map_err(io)?;
        have += chunk.len() as u64;
        on_bytes(have);
    }
    drop(file);
    if have != bytes {
        return Err(Fail::Network(format!("the download ended early ({have} of {bytes} bytes)")));
    }
    if sha256_of(dest).map_err(io)? != sha256 {
        let _ = std::fs::remove_file(dest);
        return Err(Fail::Check(format!("the checksum of {} is wrong", dest.display())));
    }
    Ok(())
}
