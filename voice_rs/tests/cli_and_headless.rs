use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

#[test]
fn voice_cli_and_headless_suite_run_without_weights_or_audio_hw() {
    let bin = env!("CARGO_BIN_EXE_leko-voice");
    let help = Command::new(bin).arg("--help").output().unwrap();
    assert!(!help.status.success());
    assert!(String::from_utf8_lossy(&help.stderr).contains("usage: leko-voice"));

    let mut child = Command::new(bin)
        .arg("--ui")
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let stdout = child.stdout.take().unwrap();
    let line = BufReader::new(stdout).lines().next().unwrap().unwrap();
    let v: serde_json::Value = serde_json::from_str(&line).unwrap();
    assert_eq!(v["status"], "ready");
    assert_eq!(v["ui"], true);
    assert!(child.try_wait().unwrap().is_none());
    child.kill().unwrap();
    let _ = child.wait().unwrap();
}
