use std::fs;

use leko_core::store::load;

fn leko(args: &[&str]) -> (i32, String, String) {
    let raw: Vec<std::ffi::OsString> = args.iter().map(std::ffi::OsString::from).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = leko_cli::run(&raw, &mut out, &mut err);
    (code, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
}

/// AC-004: a rule made through the command line gets rule-NNN, and a deleted number is never reused
#[test]
fn create_delete_create_through_the_cli_gives_a_fresh_number() {
    let dir = std::env::temp_dir().join(format!("leko-v1-rule-ids-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("rules.json");
    let store = path.to_str().unwrap();

    let first = leko(&["add-custom-rule", "--store", store, "--text", "No gossip"]);
    assert_eq!((first.0, first.1.as_str()), (0, "Added custom rule rule-001.\n"), "{}", first.2);
    let second = leko(&["add-custom-rule", "--store", store, "--text", "No sports"]);
    assert_eq!(second.1, "Added custom rule rule-002.\n", "{}", second.2);

    let removed = leko(&["remove-custom-rule", "--store", store, "--id", "rule-002"]);
    assert_eq!((removed.0, removed.1.as_str()), (0, "Removed custom rule rule-002.\n"), "{}", removed.2);
    let third = leko(&["add-custom-rule", "--store", store, "--text", "No news"]);
    assert_eq!(third.1, "Added custom rule rule-003.\n", "{}", third.2);
    let ids: Vec<String> = load(&path).unwrap().rules.into_iter().map(|rule| rule.id).collect();
    assert_eq!(ids, ["rule-001", "rule-003"]);
    let _ = fs::remove_dir_all(&dir);
}
