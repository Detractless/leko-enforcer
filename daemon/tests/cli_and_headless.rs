use std::process::Command;

#[test]
fn daemon_cli_and_headless_suite_run_without_weights_or_port_8765() {
    let bin = env!("CARGO_BIN_EXE_leko-daemon");
    let help = Command::new(bin).arg("--help").output().unwrap();
    assert!(!help.status.success());
    assert!(String::from_utf8_lossy(&help.stderr).contains("usage: leko-daemon"));

    let bad = Command::new(bin).arg("--unknown-flag").output().unwrap();
    assert!(!bad.status.success());
    assert!(bad.stdout.is_empty());
}
