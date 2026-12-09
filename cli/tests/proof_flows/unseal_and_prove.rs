use std::fs;

use leko_cli::commands::proofs::{run_scripted, UNLOCK_COMMANDS};
use leko_core::models::{Pass, Seal, TypingMode};
use leko_core::store::load;

use crate::{echoed, rule, save_rules, scripted, temp_dir, AT};

fn countdown() -> Seal {
    Seal::CountdownSeal { wait_seconds: 3600, unseal_requested_at: None }
}

/// One command on a clock that starts at `start`.
fn from(start: &str, args: &[&str]) -> (i32, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run_scripted(args, &[], start, &mut out, &mut err);
    (code, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
}

#[test]
fn unlock_commands_refuse_at_and_zone_and_read_only_commands_keep_them() {
    let dir = temp_dir("clock-flags");
    let store = save_rules(&dir, vec![rule("r", countdown(), Pass::NoPass)]);
    let path = store.to_str().unwrap();
    let before = fs::read(&store).unwrap();
    for command in UNLOCK_COMMANDS {
        for (flag, value) in [("--at", AT), ("--zone", "America/New_York")] {
            let (code, out, err) = scripted(&[command, "--store", path, "--id", "r", flag, value], &[]);
            assert_eq!((code, out.as_str()), (2, ""), "{command} {flag}: {err}");
            assert!(err.starts_with(&format!("The flag {flag} is not taken.")), "{command} {flag}: {err}");
            assert!(err.contains("Usage: leko"), "{err}");
            assert_eq!(fs::read(&store).unwrap(), before, "{command} {flag} changed the store");
        }
    }
    for args in [
        &["evaluate-rule", "--store", path, "--id", "r", "--at", AT][..],
        &["check-status", "--store", path, "--id", "r", "--at", AT, "--zone", "America/New_York"],
    ] {
        let (code, _, err) = scripted(args, &[]);
        assert_eq!(code, 0, "{args:?} keeps --at and --zone: {err}");
    }

    // request-unseal stores the start; asking again keeps it; the edit opens only after the wait.
    let (code, out, err) = from(AT, &["request-unseal", "--store", path, "r"]);
    assert_eq!((code, out.trim()), (0, "Unlock started for r. It opens in 60 minutes."), "{err}");
    let (code, out, _) = from("2026-01-01T00:30:00Z", &["request-unseal", "--store", path, "--id", "r"]);
    assert_eq!((code, out.trim()), (0, "Unlock already started for r. It opens in 30 minutes."));
    let pause = ["edit-rule", "--store", path, "--id", "r", "--field", "enabled", "--value", "false"];
    let (code, _, err) = from("2026-01-01T00:59:00Z", &pause);
    assert_eq!((code, err.as_str()), (1, "The seal blocks this change. Nothing was changed.\n"));
    assert!(load(&store).unwrap().rules[0].enabled, "blocked before the wait ends");
    let (code, _, err) = from("2026-01-01T01:00:30Z", &pause);
    assert_eq!(code, 0, "{err}");
    assert!(!load(&store).unwrap().rules[0].enabled, "allowed once the stored start plus the wait passed");

    let plain = save_rules(&temp_dir("no-countdown"), vec![rule("p", Seal::NoSeal, Pass::NoPass)]);
    let (code, out, err) = scripted(&["request-unseal", "--store", plain.to_str().unwrap(), "p"], &[]);
    assert_eq!((code, out.as_str()), (1, ""));
    assert!(err.contains("has no countdown seal"), "{err}");
    let (code, _, err) = scripted(&["request-unseal", "--store", path], &[]);
    assert!(code == 2 && err.contains("Usage: leko request-unseal"), "{err}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn edit_rule_on_a_typing_seal_asks_a_challenge_and_writes_only_on_a_correct_answer() {
    let dir = temp_dir("seal-typing");
    let seal = Seal::TypingSeal { mode: TypingMode::ExactText, length: 20 };
    let store = save_rules(&dir, vec![rule("t", seal, Pass::NoPass)]);
    let path = store.to_str().unwrap();
    let pause = ["edit-rule", "--store", path, "--id", "t", "--field", "enabled", "--value", "false"];
    let before = fs::read(&store).unwrap();

    let refusals = [
        ("a typo", echoed(&pause, true, 60), "Nothing was changed"),
        ("typed faster than a person can", echoed(&pause, false, 0), "Nothing was changed"),
        ("a closed stdin", scripted(&pause, &[]), "stdin is closed"),
        ("an empty answer", scripted(&pause, &[""]), "empty"),
    ];
    for (label, (code, out, err), word) in refusals {
        assert_eq!((code, out.as_str()), (1, ""), "{label}: {err}");
        assert!(err.contains("Type this text exactly"), "{label} shows the challenge: {err}");
        assert!(err.contains(word), "{label}: {err}");
        assert_eq!(fs::read(&store).unwrap(), before, "{label} wrote the store");
    }

    let (code, out, err) = echoed(&pause, false, 60);
    assert_eq!(code, 0, "{err}");
    let challenge = err.lines().nth(1).unwrap().to_string();
    assert!(challenge.len() >= 20, "the challenge is printed on stderr: {err}");
    assert!(!out.contains(&challenge), "the challenge never goes to stdout");
    assert!(!load(&store).unwrap().rules[0].enabled, "a correct answer applies the edit");

    let tighten = ["edit-rule", "--store", path, "--id", "t", "--field", "enabled", "--value", "true"];
    let (code, _, err) = scripted(&tighten, &[]);
    assert_eq!(code, 0, "a tighten never asks: {err}");
    assert!(!err.contains("Type this text"), "{err}");
    let _ = fs::remove_dir_all(dir);
}
