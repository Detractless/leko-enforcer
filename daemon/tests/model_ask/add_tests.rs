//! The `add` and `remove` words: the model list is read before anything is saved, a second add
//! keeps one entry, and wrong words print the usage line.

use std::process::Stdio;

use crate::rig::{dead_address, json_out, key_request, list_reply, text, write_script, Lab, Reply, Server};

const KEY: &str = "sk-test-SECRETKEY-1234567890";

fn nothing_saved(lab: &Lab) {
    assert!(!lab.list_file().exists(), "the list was written");
    assert!(lab.stored_keys().is_empty(), "a key was saved: {:?}", lab.stored_keys());
}

#[test]
fn a_bad_key_a_wrong_name_and_no_connection_add_nothing() {
    let lab = Lab::new();
    // A refused key, for each way a service says no.
    for status in [401u16, 403] {
        let server = Server::start(move |_| Reply::Json(status, "{}".to_string()));
        let out = lab.add(Some(&server.url), &key_request("openai", "gpt-4o", KEY));
        assert!(!out.status.success());
        let said = json_out(&out);
        assert_eq!((said["ok"].clone(), said["why"].as_str()), (false.into(), Some("key_refused")));
        assert!(!text(&out.stderr).trim().is_empty() && text(&out.stderr).trim().lines().count() == 1, "one plain line: {}", text(&out.stderr));
    }
    // OpenRouter lists its models for anyone, so the key is checked at its key address.
    let router = Server::start(|req| if req.path == "/key" { Reply::Json(401, "{}".to_string()) } else { list_reply(&["a/b"]) });
    let said = json_out(&lab.add(Some(&router.url), &key_request("openrouter", "a/b", KEY)));
    assert_eq!(said["why"], "key_refused", "a public list must not let a bad key through");
    assert!(router.requests().iter().any(|r| r.path == "/key"));
    // A wrong name: its own reason and up to three close names.
    let names = ["gpt-4o", "gpt-4o-mini", "gpt-4.1", "gpt-4.1-mini", "whisper-1"];
    let server = Server::start(move |req| if req.path.starts_with("/models/") { Reply::Json(404, "{}".to_string()) } else { list_reply(&names) });
    let said = json_out(&lab.add(Some(&server.url), &key_request("openai", "gpt-4p", KEY)));
    assert_eq!(said["why"], "no_model");
    let close: Vec<&str> = said["close"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
    assert!(close.len() <= 3 && close.contains(&"gpt-4o"), "{close:?}");
    // No connection, and a service that never answers (the time limit is cut short for the test).
    let said = json_out(&lab.add(Some(&dead_address()), &key_request("openai", "gpt-4o", KEY)));
    assert_eq!(said["why"], "offline");
    let hung = Server::start(|_| Reply::Hang);
    let out = lab.run(&["add"], Some(&hung.url), &["--timeout-ms", "400"], &key_request("openai", "gpt-4o", KEY).to_string());
    assert_eq!(json_out(&out)["why"], "slow");
    nothing_saved(&lab);

    // A key pasted with spaces and a line end is trimmed and works; Google's "models/" prefix is no matter.
    let google = Server::start(|_| Reply::Json(200, "{\"data\":[{\"id\":\"models/gemini-2.0-flash\"}]}".to_string()));
    let said = json_out(&lab.add(Some(&google.url), &key_request("google", "gemini-2.0-flash", &format!("  {KEY} \r\n"))));
    assert_eq!(said["ok"], true, "{said}");
    assert_eq!(lab.key_of(said["id"].as_str().unwrap()).as_deref(), Some(KEY));
    assert_eq!(google.requests()[0].header("authorization"), Some(format!("Bearer {KEY}").as_str()));
    // Anthropic pages its list: a model on the second page is found.
    let pages = Server::start(|req| if req.path.contains("after_id=a1") {
        Reply::Json(200, "{\"data\":[{\"id\":\"b1\"}],\"has_more\":false,\"last_id\":\"b1\"}".to_string())
    } else {
        Reply::Json(200, "{\"data\":[{\"id\":\"a1\"}],\"has_more\":true,\"last_id\":\"a1\"}".to_string())
    });
    assert_eq!(json_out(&lab.add(Some(&pages.url), &key_request("anthropic", "b1", KEY)))["ok"], true);
    // A name the list does not show but the service knows by itself (an alias).
    let alias = Server::start(|req| if req.path == "/models/gpt-alias" { Reply::Json(200, "{\"id\":\"gpt-alias\"}".to_string()) } else { list_reply(&["gpt-4o"]) });
    assert_eq!(json_out(&lab.add(Some(&alias.url), &key_request("openai", "gpt-alias", KEY)))["ok"], true);
    assert_eq!(lab.list_ids().len(), 3);
}

#[test]
fn wrong_words_print_usage_and_a_second_add_keeps_one_entry() {
    let lab = Lab::new();
    for words in [vec![], vec!["frob"], vec!["add", "extra"], vec!["ask"], vec!["remove"], vec!["add", "--bogus"]] {
        let out = lab.command(&words, None, &[]).stdin(Stdio::null()).output().unwrap();
        assert_eq!(out.status.code(), Some(2), "{words:?}");
        assert!(text(&out.stderr).contains("usage: leko-model-ask"), "{words:?}: {}", text(&out.stderr));
        assert!(text(&out.stdout).is_empty(), "{words:?}");
    }
    nothing_saved(&lab);

    // The same model twice: one entry, and the second answer says so. A name like a built-in one
    // is a different model with an id of its own.
    let server = Server::start(|_| list_reply(&["gpt-4o", "claude"]));
    let first = json_out(&lab.add(Some(&server.url), &key_request("openai", "gpt-4o", KEY)));
    let second = json_out(&lab.add(Some(&server.url), &key_request("openai", "gpt-4o", KEY)));
    assert_eq!((first["already"].clone(), second["already"].clone()), (false.into(), true.into()));
    assert_eq!((&first["id"], &first["name"]), (&second["id"], &"gpt-4o".into()));
    assert_eq!(lab.list_ids(), vec![first["id"].as_str().unwrap().to_string()]);
    let named_like_a_built_in = json_out(&lab.add(Some(&server.url), &key_request("openai", "claude", KEY)));
    assert_eq!(named_like_a_built_in["id"], "own-claude");
    let tool = lab.tmp.path().join("bin dir").join("answer.sh");
    write_script(&tool, "#!/bin/sh\necho yes\n");
    let tool_request = serde_json::json!({ "kind": "tool", "name": "Claude", "command": tool.to_str().unwrap(), "args": "-x" });
    let added = json_out(&lab.add(None, &tool_request));
    assert_eq!((added["ok"].clone(), added["id"].as_str()), (true.into(), Some("own-claude-2")), "{added}");
    assert_eq!(json_out(&lab.add(None, &tool_request))["already"], true);
    assert_eq!(lab.list_ids().len(), 3);

    // Removing one removes that one only, with its key; a second remove is harmless.
    let out = lab.run(&["remove", "own-claude"], None, &[], "");
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert_eq!(json_out(&out)["removed"], true);
    assert_eq!(lab.list_ids(), vec!["own-gpt-4o".to_string(), "own-claude-2".to_string()]);
    assert_eq!(lab.stored_keys(), vec!["own-gpt-4o".to_string()]);
    assert_eq!(json_out(&lab.run(&["remove", "own-claude"], None, &[], ""))["removed"], false);
    assert!(lab.run(&["remove", "own-claude-2"], None, &[], "").status.success());
    assert!(tool.exists(), "the user's own program is never touched");
    assert_eq!(lab.run(&["remove", "claude"], None, &[], "").status.code(), Some(1), "a built-in id is not an added one");

    // A broken list: adds and removes are refused and the file stays as it is.
    std::fs::write(lab.list_file(), "{\"version\":1,\"models\":[").unwrap();
    let out = lab.add(Some(&server.url), &key_request("openai", "gpt-4o", KEY));
    assert_eq!(json_out(&out)["why"], "list_broken");
    assert_eq!(text(&out.stderr).trim().lines().count(), 1);
    assert!(!lab.run(&["remove", "own-gpt-4o"], None, &[], "").status.success());
    assert_eq!(std::fs::read_to_string(lab.list_file()).unwrap(), "{\"version\":1,\"models\":[");
}
