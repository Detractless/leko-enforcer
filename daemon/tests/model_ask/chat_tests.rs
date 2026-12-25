//! The `ask` word: a message is sent in the shape of each service and the answer text is read
//! out of the reply; a tool of the user gets the message on its input and no shell.

use std::os::unix::process::CommandExt;
use std::process::Stdio;

use crate::rig::{json_out, key_request, list_reply, text, write_script, Lab, Reply, Server};

const KEY: &str = "sk-test-SECRETKEY-1234567890";

/// A service that lists one model and answers a message in its own shape.
fn service(shape: &'static str, model: &'static str) -> Server {
    Server::start(move |req| match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/key") => Reply::Json(200, "{\"data\":{}}".to_string()),
        ("GET", p) if p.starts_with("/models") && shape == "anthropic" => Reply::Json(200, format!("{{\"data\":[{{\"id\":\"{model}\"}}],\"has_more\":false}}")),
        ("GET", p) if p.starts_with("/models") => list_reply(&[model]),
        ("POST", "/messages") => Reply::Json(200, "{\"content\":[{\"type\":\"thinking\",\"thinking\":\"hm\"},{\"type\":\"text\",\"text\":\"anthropic says hi\"}]}".to_string()),
        ("POST", "/chat/completions") => Reply::Json(200, "{\"choices\":[{\"message\":{\"role\":\"assistant\",\"content\":\"openai style says hi\"}}]}".to_string()),
        _ => Reply::Json(404, "{}".to_string()),
    })
}

#[test]
fn each_service_shape_is_asked_and_read() {
    let lab = Lab::new();
    let cases = [
        ("openai", "gpt-4o", "openai style says hi", "max_completion_tokens"),
        ("google", "gemini-x", "openai style says hi", "max_tokens"),
        ("openrouter", "vendor/model-x", "openai style says hi", "max_tokens"),
        ("other", "local-x", "openai style says hi", "max_tokens"),
        ("anthropic", "claude-x", "anthropic says hi", "max_tokens"),
    ];
    for (name, model, want, limit_field) in cases {
        let shape = if name == "anthropic" { "anthropic" } else { "openai" };
        let server = service(shape, model);
        let mut request = key_request(name, model, KEY);
        if name == "other" { request["address"] = "https://models.example.com/v1".into(); }
        let added = json_out(&lab.add(Some(&server.url), &request));
        assert_eq!(added["ok"], true, "{name}: {added}");
        let id = added["id"].as_str().unwrap();
        let before = server.hits();
        let out = lab.ask(id, Some(&server.url), &[], "What is the time?\nPlease answer.");
        assert!(out.status.success(), "{name}: {}", text(&out.stderr));
        assert_eq!(json_out(&out)["result"], want, "{name}");
        assert_eq!(text(&out.stdout).trim().lines().count(), 1, "one JSON line");
        let sent = &server.requests()[before];
        let (path, body) = (if shape == "anthropic" { "/messages" } else { "/chat/completions" }, sent.json());
        assert_eq!((sent.method.as_str(), sent.path.as_str()), ("POST", path), "{name}");
        assert_eq!(body["model"], model);
        assert_eq!(body["messages"][0]["role"], "user");
        assert_eq!(body["messages"][0]["content"], "What is the time?\nPlease answer.");
        assert!(body[limit_field].as_u64().unwrap_or(0) > 0, "{name} sets {limit_field}: {body}");
        let other = if limit_field == "max_tokens" { "max_completion_tokens" } else { "max_tokens" };
        assert!(body.get(other).is_none(), "{name} must not send {other}");
        if shape == "anthropic" {
            assert_eq!((sent.header("x-api-key"), sent.header("anthropic-version")), (Some(KEY), Some("2023-06-01")));
        } else {
            assert_eq!(sent.header("authorization"), Some(format!("Bearer {KEY}").as_str()));
        }
    }

    // Failures end non-zero with one plain line and nothing on the output.
    let id = lab.list_ids()[0].clone();
    let refused = Server::start(|_| Reply::Json(401, "{}".to_string()));
    let empty = Server::start(|_| Reply::Json(200, "{\"choices\":[{\"message\":{\"content\":\"\"}}]}".to_string()));
    let junk = Server::start(|_| Reply::Json(200, "<html>".to_string()));
    let huge = Server::start(|_| Reply::Json(200, format!("{{\"choices\":[{{\"message\":{{\"content\":\"{}\"}}}}]}}", "a".repeat(2 * 1024 * 1024))));
    let hung = Server::start(|_| Reply::Hang);
    for (what, server, extra) in [("refused", &refused, vec![]), ("empty", &empty, vec![]), ("junk", &junk, vec![]), ("huge", &huge, vec![]), ("hung", &hung, vec!["--timeout-ms", "400"])] {
        let out = lab.ask(&id, Some(&server.url), &extra, "hello");
        assert!(!out.status.success() && text(&out.stdout).is_empty(), "{what}");
        assert!(text(&out.stderr).trim().lines().count() == 1 && !text(&out.stderr).contains("SECRETKEY"), "{what}: {}", text(&out.stderr));
    }
    assert!(!lab.ask("own-nothing", None, &[], "hello").status.success(), "an unknown id fails");
    assert!(!lab.ask(&id, None, &[], "   ").status.success(), "an empty message is not sent");
    // The key is gone from the Keychain: the answer fails with its own line and sends nothing.
    std::fs::remove_file(lab.keys_dir().join(&id)).unwrap();
    let quiet = service("openai", "gpt-4o");
    let out = lab.ask(&id, Some(&quiet.url), &[], "hello");
    assert!(!out.status.success());
    assert_eq!(quiet.hits(), 0);
}

#[test]
fn a_custom_tool_gets_the_prompt_and_no_shell_reads_its_words() {
    let lab = Lab::new();
    let dir = lab.tmp.path().join("my tools");
    let tool = dir.join("ask tool.sh");
    // It writes down its words, its input and the group it runs in, then answers.
    write_script(&tool, &format!(
        "#!/bin/sh\nfor a in \"$@\"; do printf '%s\\n' \"$a\"; done > '{d}/words.txt'\ncat > '{d}/input.txt'\nps -o pgid= -p $$ | tr -d ' ' > '{d}/pgid.txt'\nprintf '  the answer \\n\\n'\n",
        d = dir.display()
    ));
    let args = "-p 'two words' \"say \\\"hi\\\"\"; touch PWNED $(touch PWNED2) | cat";
    let request = serde_json::json!({ "kind": "tool", "name": "My tool", "command": tool.to_str().unwrap(), "args": args });
    let added = json_out(&lab.add(None, &request));
    assert_eq!(added["ok"], true, "{added}");
    let id = added["id"].as_str().unwrap();
    let list = std::fs::read_to_string(lab.list_file()).unwrap();
    assert!(list.contains(tool.to_str().unwrap()), "the absolute path is saved");

    let mut cmd = lab.command(&["ask", id], None, &[]);
    cmd.process_group(0).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().unwrap();
    std::io::Write::write_all(&mut child.stdin.take().unwrap(), "Line one\nLine two".as_bytes()).unwrap();
    let helper_group = child.id();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert_eq!(json_out(&out)["result"], "the answer", "the plain output, trimmed, is the answer");
    assert_eq!(std::fs::read_to_string(dir.join("input.txt")).unwrap(), "Line one\nLine two");
    let words: Vec<String> = std::fs::read_to_string(dir.join("words.txt")).unwrap().lines().map(str::to_string).collect();
    assert_eq!(words, vec!["-p", "two words", "say \"hi\";", "touch", "PWNED", "$(touch", "PWNED2)", "|", "cat"], "{words:?}");
    for planted in ["PWNED", "PWNED2"] {
        assert!(!dir.join(planted).exists() && !std::env::current_dir().unwrap().join(planted).exists(), "{planted}: a second command ran");
    }
    assert_eq!(std::fs::read_to_string(dir.join("pgid.txt")).unwrap().trim(), helper_group.to_string(), "the tool stays in the group of the helper");

    // A bare name is found and saved with its absolute path; a missing or unrunnable one is refused.
    let found = json_out(&lab.add(None, &serde_json::json!({ "kind": "tool", "name": "Shell", "command": "sh", "args": "-c 'echo hi'" })));
    assert_eq!(found["ok"], true, "{found}");
    assert!(std::fs::read_to_string(lab.list_file()).unwrap().contains("/sh\""));
    let before = std::fs::read(lab.list_file()).unwrap();
    let plain = dir.join("plain.txt");
    std::fs::write(&plain, "x").unwrap();
    for (command, why) in [("no-such-tool-zq", "tool_missing"), ("/no/such/dir/tool", "tool_missing"), (plain.to_str().unwrap(), "tool_not_run"), ("relative/tool", "tool_missing")] {
        let out = lab.add(None, &serde_json::json!({ "kind": "tool", "name": "Bad", "command": command, "args": "" }));
        assert_eq!(json_out(&out)["why"], why, "{command}");
        assert!(!out.status.success());
    }
    assert_eq!(std::fs::read(lab.list_file()).unwrap(), before, "nothing was added");

    // A tool that prints nothing or ends with an error is a failure, not an empty answer.
    for (what, script) in [("silent", "#!/bin/sh\ncat > /dev/null\n"), ("failing", "#!/bin/sh\ncat > /dev/null\necho partial\nexit 3\n")] {
        let path = dir.join(format!("{what}.sh"));
        write_script(&path, script);
        let added = json_out(&lab.add(None, &serde_json::json!({ "kind": "tool", "name": what, "command": path.to_str().unwrap(), "args": "" })));
        let out = lab.ask(added["id"].as_str().unwrap(), None, &[], "hello");
        assert!(!out.status.success() && text(&out.stdout).is_empty(), "{what}");
    }
}
