//! The native messaging host loop: read framed messages, record heartbeats, reply with the seq.
//! Frames are a 4-byte native-endian length followed by JSON, capped at 1 MiB.

pub mod bundle_facts;
pub mod heartbeat_message;
pub mod parent_browser;

use std::io::{self, Read, Write};
use std::path::Path;

const MAX_FRAME: usize = 1024 * 1024;

fn read_frame(input: &mut impl Read) -> Option<Vec<u8>> {
    let mut len_bytes = [0u8; 4];
    input.read_exact(&mut len_bytes).ok()?;
    let len = u32::from_ne_bytes(len_bytes) as usize;
    if len > MAX_FRAME {
        return None;
    }
    let mut frame = vec![0u8; len];
    input.read_exact(&mut frame).ok()?;
    Some(frame)
}

fn write_frame(output: &mut impl Write, reply: &serde_json::Value) -> io::Result<()> {
    let bytes = serde_json::to_vec(reply)?;
    output.write_all(&(bytes.len() as u32).to_ne_bytes())?;
    output.write_all(&bytes)?;
    output.flush()
}

/// Serve frames until EOF, a bad length, or a closed output: one reply per frame, never an echo.
pub fn serve(
    input: &mut impl Read,
    output: &mut impl Write,
    args: &[String],
    parent_bundle: Option<&str>,
    now_ms: &dyn Fn() -> i64,
    heartbeat_dir: &Path,
) {
    while let Some(frame) = read_frame(input) {
        let reply = heartbeat_message::handle(&frame, args, parent_bundle, now_ms(), heartbeat_dir);
        if write_frame(output, &reply).is_err() {
            break;
        }
    }
}

/// The real host: identity from the process tree, clock from the system, folder from the
/// Leko support directory.
pub fn run_process() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let parent = parent_browser::find_parent_browser();
    let dir = leko_core::enforcement::browser_guard::heartbeat_dir(&leko_core::store::default_pill_config_dir());
    let now = || {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0)
    };
    serve(&mut io::stdin().lock(), &mut io::stdout().lock(), &args, parent.as_deref(), &now, &dir);
}
