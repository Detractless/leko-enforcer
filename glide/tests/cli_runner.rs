use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn cli_runner_handles_valid_empty_and_invalid_inputs() {
    let bin = env!("CARGO_BIN_EXE_glide-eval-cli");

    let bad_arg = Command::new(bin)
        .arg("--unknown-flag")
        .output()
        .expect("run bad arg");
    assert!(!bad_arg.status.success());
    assert!(!String::from_utf8_lossy(&bad_arg.stderr).trim().is_empty());
    assert!(bad_arg.stdout.is_empty());

    let tmp = tempfile::tempdir().expect("tempdir");
    let missing_dir = tmp.path().join("does-not-exist");
    let missing_out = Command::new(bin)
        .args(["--model-dir", missing_dir.to_str().unwrap()])
        .output()
        .expect("run missing dir");
    assert!(!missing_out.status.success());
    assert!(String::from_utf8_lossy(&missing_out.stderr).contains("missing model"));
    assert!(!missing_dir.exists());

    let corrupt_dir = tmp.path().join("corrupt");
    fs::create_dir_all(&corrupt_dir).unwrap();
    let manifest_path = corrupt_dir.join("manifest.json");
    fs::write(&manifest_path, "{\"format_version\":1,\"model_name\":\"glide-0.4b\",\"files\":{}}").unwrap();
    let corrupt_out = Command::new(bin)
        .args(["--model-dir", corrupt_dir.to_str().unwrap()])
        .output()
        .expect("run corrupt dir");
    assert!(!corrupt_out.status.success());
    assert!(!String::from_utf8_lossy(&corrupt_out.stderr).trim().is_empty());
    assert_eq!(
        fs::read_to_string(&manifest_path).unwrap(),
        "{\"format_version\":1,\"model_name\":\"glide-0.4b\",\"files\":{}}"
    );

    let real_dir = leko_glide::resolve_model_dir(None).expect("resolve dir");
    if real_dir.join("manifest.json").is_file() {
        let mut child = Command::new(bin)
            .args(["--model-dir", real_dir.to_str().unwrap()])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn empty stdin");
        child.stdin.take().unwrap().write_all(b"\n   \n").unwrap();
        let empty_out = child.wait_with_output().expect("wait empty stdin");
        assert!(empty_out.status.success());
        assert_eq!(String::from_utf8_lossy(&empty_out.stdout).trim(), "{\"processed\":0}");

        let mut valid_child = Command::new(bin)
            .args(["--model-dir", real_dir.to_str().unwrap()])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn valid cli");
        let payload = "{\"mode\":\"choice\",\"state\":\"block youtube\",\"instructions\":\"Intent?\",\"options\":[[\"change_state\",\"Change rule\"],[\"inspect_state\",\"Inspect rule\"]]}\n";
        valid_child.stdin.take().unwrap().write_all(payload.as_bytes()).unwrap();
        let valid_out = valid_child.wait_with_output().expect("wait valid cli");
        assert!(
            valid_out.status.success(),
            "stderr: {}",
            String::from_utf8_lossy(&valid_out.stderr)
        );
        let parsed: serde_json::Value =
            serde_json::from_slice(&valid_out.stdout).expect("parse cli stdout json");
        assert_eq!(parsed["predicted"], "change_state");
    }
}
