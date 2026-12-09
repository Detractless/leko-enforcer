//! Restart Seal in the CLI: it saves and shows by name, and `request-unseal` stores a request
//! that opens the seal only on a later boot.

use std::fs;

use leko_cli::commands::proofs::run_on_boot;
use leko_core::models::{Pass, Seal};
use leko_core::store::load;
use leko_core::store::proof_state::proof_state_path;

use crate::{rule, save_rules, scripted, temp_dir, AT};

/// One command on the boot `boot`, `uptime` seconds after it started.
fn on_boot(boot: &str, uptime: u64, args: &[&str]) -> (i32, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run_on_boot(args, AT, boot, uptime, &mut out, &mut err);
    (code, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
}

#[test]
fn a_restart_seal_rule_saves_and_shows_as_restart_seal() {
    let dir = temp_dir("restart-show");
    let store = dir.join("rules.json");
    let path = store.to_str().unwrap();
    let (code, _, err) = scripted(
        &[
            "create-rule", "--store", path, "--id", "r", "--name", "Restart rule",
            "--target", r#"{"kind":"specific_apps","apps":["com.example.Bad"]}"#,
            "--seal", r#"{"kind":"restart_seal"}"#, "--penalty", r#""force_close_penalty""#,
        ],
        &[],
    );
    assert_eq!(code, 0, "{err}");
    assert_eq!(load(&store).unwrap().rules[0].seal, Seal::RestartSeal);
    let raw = fs::read_to_string(&store).unwrap();
    assert!(raw.contains(r#""kind": "restart_seal""#) || raw.contains(r#""kind":"restart_seal""#), "{raw}");

    let (code, out, err) = scripted(&["show-rule", "--store", path, "--id", "r"], &[]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("Seal: Restart Seal"), "{out}");
    let (code, out, _) = scripted(&["list-rules", "--store", path], &[]);
    assert_eq!(code, 0);
    assert!(out.contains("Seal: Restart Seal"), "{out}");
    assert!(!out.contains("RestartSeal"), "no raw debug name: {out}");
}

#[test]
fn request_unseal_on_a_restart_seal_unlocks_only_after_a_new_boot() {
    let dir = temp_dir("restart-unseal");
    let store = save_rules(&dir, vec![rule("r", Seal::RestartSeal, Pass::NoPass)]);
    let path = store.to_str().unwrap();
    let pause = ["edit-rule", "--store", path, "--id", "r", "--field", "enabled", "--value", "false"];

    // No request yet: even a fresh boot does not open it.
    let (code, _, err) = on_boot("boot-b", 60, &pause);
    assert_eq!(code, 1, "a reboot with no request before it stays sealed: {err}");

    let (code, out, err) = on_boot("boot-a", 3600, &["request-unseal", "--store", path, "r"]);
    assert_eq!((code, out.trim()), (0, "Unlock started for r. Restart your Mac to finish it."), "{err}");
    let proof = proof_state_path(&store);
    let first = fs::read(&proof).unwrap();
    let (code, out, _) = on_boot("boot-a", 7200, &["request-unseal", "--store", path, "--id", "r"]);
    assert_eq!((code, out.trim()), (0, "Unlock already started for r. Restart your Mac to finish it."));
    assert_eq!(fs::read(&proof).unwrap(), first, "a second request keeps the first");

    // Same boot: refused, whatever the clock says.
    let (code, _, err) = on_boot("boot-a", 9000, &pause);
    assert_eq!((code, err.as_str()), (1, "The seal blocks this change. Nothing was changed.\n"));
    assert!(load(&store).unwrap().rules[0].enabled);
    // The request boot was long ago: a boot more than 24 hours old does not count.
    let (code, _, _) = on_boot("boot-c", 90_000, &pause);
    assert_eq!(code, 1, "a reboot more than 24 hours old stays sealed");

    // A corrupt proof file refuses and is left as it was.
    let corrupt = b"{ not json".to_vec();
    fs::write(&proof, &corrupt).unwrap();
    let (code, _, err) = on_boot("boot-a", 100, &["request-unseal", "--store", path, "r"]);
    assert_eq!(code, 1, "{err}");
    assert_eq!(fs::read(&proof).unwrap(), corrupt, "the corrupt proof file was overwritten");
    fs::write(&proof, &first).unwrap();

    let (code, _, err) = on_boot("boot-b", 120, &pause);
    assert_eq!(code, 0, "a new boot after the request opens the seal: {err}");
    assert!(!load(&store).unwrap().rules[0].enabled);
}
