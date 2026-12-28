//! A shell-script stand-in for the `--stt-worker` process, for tests that count how often the
//! worker is started. A test file includes this file by path.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// Mock `--stt-worker`: logs each spawn to `<script>.spawns`, waits `ready` s before its ready line,
/// then answers each request with "mock text" after `decode` s. Returns (script, model dir).
pub fn mock_stt(dir: &Path, ready: &str, decode: &str) -> (PathBuf, PathBuf) {
    let model = dir.join("model");
    fs::create_dir_all(&model).unwrap();
    fs::write(model.join("tokens.txt"), "").unwrap();
    fs::write(model.join("encoder.onnx"), "").unwrap();
    let script = dir.join("mock-stt.sh");
    let body = format!(
        "#!/bin/sh\necho spawn >> \"$0.spawns\"\nsleep {ready}\necho '{{\"ready\":true,\"load_ms\":1,\"version\":\"mock\",\"protocol\":1}}'\nwhile :; do\n  n=$(dd bs=65536 count=1 2>/dev/null | wc -c)\n  [ \"$n\" -gt 0 ] || exit 0\n  sleep {decode}\n  echo '{{\"text\":\"mock text\",\"decode_ms\":1}}'\ndone\n"
    );
    fs::write(&script, body).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    (script, model)
}

/// How many times the script at `script` was started.
pub fn spawn_count(script: &Path) -> usize {
    fs::read_to_string(format!("{}.spawns", script.display())).map(|s| s.lines().count()).unwrap_or(0)
}
