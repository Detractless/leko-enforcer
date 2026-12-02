use std::process::Command;

#[test]
fn voice_cli_and_headless_suite_run_without_weights_or_audio_hw() {
    let bin = env!("CARGO_BIN_EXE_leko-voice");
    let help = Command::new(bin).arg("--help").output().unwrap();
    assert!(!help.status.success());
    assert!(String::from_utf8_lossy(&help.stderr).contains("usage: leko-voice"));

    let ok = Command::new(bin).arg("--ui").output().unwrap();
    assert!(ok.status.success());
    let v: serde_json::Value = serde_json::from_slice(&ok.stdout).unwrap();
    assert_eq!(v["status"], "ready");
    assert_eq!(v["ui"], true);
}
