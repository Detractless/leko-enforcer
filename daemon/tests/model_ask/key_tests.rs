//! Where a key may be: on the input of the helper, in the Keychain, in one request header of its
//! own service, and nowhere else.

use std::io::Write;
use std::process::Stdio;
use std::time::Duration;

use crate::rig::{json_out, key_request, list_reply, text, Lab, Reply, Server};

const KEY: &str = "sk-test-SECRETKEY-1234567890";

/// Every file under a folder whose bytes hold the needle.
fn files_holding(dir: &std::path::Path, needle: &str) -> Vec<String> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() { found.extend(files_holding(&path, needle)); }
        else if std::fs::read(&path).map(|b| b.windows(needle.len()).any(|w| w == needle.as_bytes())).unwrap_or(false) { found.push(path.display().to_string()); }
    }
    found
}

#[test]
fn the_key_is_only_ever_on_the_input_and_in_the_key_store() {
    let lab = Lab::new();
    // The service lists models slowly, so the running program can be looked at.
    let server = Server::start(|_| Reply::Slow(1500, 200, serde_json::json!({ "data": [{ "id": "gpt-4o" }] }).to_string()));
    let request = format!("{{\"kind\":\"key\",\"service\":\"openai\",\"model\":\"gpt-4o\",\"key\":\"  {KEY}\\n\"}}");
    let mut child = lab.command(&["add"], Some(&server.url), &[]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(request.as_bytes()).unwrap();
    std::thread::sleep(Duration::from_millis(500));
    for flags in ["-ww", "-E"] {
        let seen = std::process::Command::new("ps").args([flags, "-p", &child.id().to_string(), "-o", "command="]).output().unwrap();
        let line = text(&seen.stdout);
        assert!(line.contains("leko-model-ask") && !line.contains(KEY) && !line.contains("SECRETKEY"), "process list ({flags}): {line}");
    }
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "{}", text(&out.stderr));
    let answer = json_out(&out);
    let id = answer["id"].as_str().unwrap().to_string();
    assert_eq!(answer["ok"], true);

    assert_eq!(lab.key_of(&id).as_deref(), Some(KEY), "the key is in the key store, trimmed");
    for (what, bytes) in [("output", &out.stdout), ("error output", &out.stderr)] {
        assert!(!text(bytes).contains("SECRETKEY"), "{what}");
    }
    let fake = lab.fake.parent().unwrap();
    for log in ["calls.log", "env.log"] {
        let seen = std::fs::read_to_string(fake.join(log)).unwrap();
        assert!(!seen.contains("SECRETKEY"), "the key program was called with the key in {log}: {seen}");
    }
    assert!(std::fs::read_to_string(fake.join("calls.log")).unwrap().contains("ARGS: -i"), "the key goes in through the input");
    let loose: Vec<String> = files_holding(lab.tmp.path(), "SECRETKEY").into_iter().filter(|f| !f.contains("/keys/")).collect();
    assert!(loose.is_empty(), "files that hold the key: {loose:?}");
    assert!(!std::fs::read_to_string(lab.list_file()).unwrap().contains("SECRETKEY"));
    for req in server.requests() {
        assert!(!req.path.contains("SECRETKEY"), "the key is in an address: {}", req.path);
        assert_eq!(req.header("authorization"), Some(format!("Bearer {KEY}").as_str()));
    }

    // A refusing service that repeats the key in its answer: the key is still not printed.
    let echo = Server::start(|req| Reply::Json(401, format!("{{\"error\":\"bad key {}\"}}", req.header("authorization").unwrap_or(""))));
    let lab2 = Lab::new();
    let out = lab2.add(Some(&echo.url), &key_request("openai", "gpt-4o", KEY));
    assert!(!out.status.success());
    assert!(!text(&out.stdout).contains("SECRETKEY") && !text(&out.stderr).contains("SECRETKEY"));
    // A key that is empty, too long or not plain printable letters is refused and never echoed.
    // (A space, a quote or a backslash inside a key is taken: the key goes to the Keychain as hex.)
    for bad in ["has\ttab", "has\u{e9}accent", "", "k".repeat(1001).as_str()] {
        let out = lab2.add(Some(&echo.url), &key_request("openai", "gpt-4o", bad));
        assert_eq!(json_out(&out)["why"], "key_chars", "{bad:?}");
        assert!(!text(&out.stdout).contains(bad) || bad.is_empty());
    }
    assert!(lab2.stored_keys().is_empty() && !lab2.list_file().exists());
}

#[test]
fn a_locked_keychain_adds_nothing_and_never_shows_the_key() {
    let lab = Lab::new();
    let server = Server::start(|_| list_reply(&["gpt-4o"]));
    std::fs::write(lab.fake.parent().unwrap().join("locked"), "").unwrap();
    let out = lab.add(Some(&server.url), &key_request("openai", "gpt-4o", KEY));
    assert!(!out.status.success());
    assert_eq!(json_out(&out)["why"], "keychain");
    assert!(!text(&out.stderr).contains("SECRETKEY") && !lab.list_file().exists());
}

#[test]
fn a_key_goes_to_its_own_service_and_never_follows_a_redirect() {
    let lab = Lab::new();
    let stranger = Server::start(|_| list_reply(&["gpt-4o"]));
    let stranger_url = stranger.url.clone();
    let server = Server::start(move |_| Reply::Redirect(format!("{stranger_url}/models")));
    let out = lab.add(Some(&server.url), &key_request("openai", "gpt-4o", KEY));
    assert!(!out.status.success());
    assert_eq!(json_out(&out)["why"], "redirect");
    assert_eq!(stranger.hits(), 0, "the key was handed to the address in the redirect");
    assert!(lab.stored_keys().is_empty() && !lab.list_file().exists());

    // A redirect on the message itself is not followed either.
    let second = Server::start(|_| Reply::Json(200, "{\"choices\":[{\"message\":{\"content\":\"hi\"}}]}".to_string()));
    let second_url = second.url.clone();
    let ok = Server::start(move |req| if req.method == "GET" { list_reply(&["gpt-4o"]) } else { Reply::Redirect(format!("{second_url}/chat")) });
    let added = json_out(&lab.add(Some(&ok.url), &key_request("openai", "gpt-4o", KEY)));
    let out = lab.ask(added["id"].as_str().unwrap(), Some(&ok.url), &[], "hello");
    assert!(!out.status.success() && text(&out.stdout).is_empty(), "{}", text(&out.stdout));
    assert!(text(&out.stderr).contains("not followed"), "{}", text(&out.stderr));
    assert_eq!(second.hits(), 0, "the message and the key went to the address in the redirect");

    // An "Other" address that is not https is refused before anything is sent.
    let quiet = Server::start(|_| list_reply(&["gpt-4o"]));
    for (base, address) in [(None, quiet.url.clone()), (Some(quiet.url.as_str()), "http://models.example.com/v1".to_string()), (None, "ftp://x.example.com".to_string())] {
        let request = serde_json::json!({ "kind": "key", "service": "other", "address": address, "model": "gpt-4o", "key": KEY });
        let out = lab.add(base, &request);
        assert_eq!(json_out(&out)["why"], "not_https", "{address}");
    }
    assert_eq!(quiet.hits(), 0);
    // Test options never point at a real address: a non-loopback test address is a usage error.
    let out = lab.run(&["add"], Some("https://api.openai.com/v1"), &[], "{}");
    assert_eq!(out.status.code(), Some(2));

    // The key travels in one header of the right shape and nowhere else.
    let seen = Server::start(|req| if req.path.starts_with("/models") { Reply::Json(200, "{\"data\":[{\"id\":\"claude-x\"}],\"has_more\":false}".to_string()) } else { Reply::Json(404, "{}".to_string()) });
    let out = lab.add(Some(&seen.url), &key_request("anthropic", "claude-x", KEY));
    assert!(out.status.success(), "{}", text(&out.stderr));
    let req = &seen.requests()[0];
    assert_eq!((req.header("x-api-key"), req.header("anthropic-version")), (Some(KEY), Some("2023-06-01")));
    assert_eq!(req.header("authorization"), None);
    assert_eq!(req.header("user-agent"), Some("leko-model-ask"), "a plain client name and nothing about the user");
}
