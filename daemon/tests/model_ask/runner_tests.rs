//! The local runner of `leko-model-ask`: its command line, who may reach it, how it ends in every
//! case, and the words that report a missing runner. A stand-in script plays llama-server: it
//! writes down how it was called and idles. No real model runs and nothing leaves this Mac.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::rig::{json_out, text, write_script, Lab};

const IDLE_RUNNER: &str = r#"#!/bin/sh
D="$(dirname "$0")"
for a in "$@"; do echo "$a" >> "$D/args.log"; done
echo "--call--" >> "$D/args.log"
env >> "$D/env.log"
echo "$LLAMA_API_KEY" >> "$D/key.log"
if [ -f "$D/fail-first" ] && [ ! -f "$D/tried" ]; then touch "$D/tried"; exit 3; fi
echo $$ > "$D/pid"
if [ -f "$D/short-life" ]; then sleep 2; exit 0; fi
while true; do sleep 1; done
"#;

fn model_bytes() -> Vec<u8> {
    let mut b = b"GGUF".to_vec();
    b.extend(3u32.to_le_bytes());
    b.extend(3u64.to_le_bytes());
    b.extend(2u64.to_le_bytes());
    b.resize(8192, 1);
    b
}

struct Rig {
    lab: Lab,
    runner: PathBuf,
    id: String,
}

fn rig() -> Rig {
    let lab = Lab::new();
    let runner = lab.tmp.path().join("fake-llama").join("llama-server");
    write_script(&runner, IDLE_RUNNER);
    let model = lab.tmp.path().join("m.gguf");
    std::fs::write(&model, model_bytes()).unwrap();
    let said = json_out(&lab.run(&["add"], None, &[], &json!({ "kind": "file", "path": model.to_str().unwrap() }).to_string()));
    let id = said["id"].as_str().unwrap().to_string();
    Rig { lab, runner, id }
}

impl Rig {
    fn dir(&self) -> PathBuf { self.runner.parent().unwrap().to_path_buf() }
    fn note(&self, name: &str) -> String { std::fs::read_to_string(self.dir().join(name)).unwrap_or_default() }
    fn record(&self) -> PathBuf { self.lab.support.join("local-runner.json") }

    fn serve(&self, extra_env: &[(&str, &str)]) -> (Child, Value) {
        let mut cmd = self.lab.command(&["serve", &self.id], None, &["--llama-server", self.runner.to_str().unwrap()]);
        for (k, v) in extra_env { cmd.env(k, v); }
        let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let mut line = String::new();
        BufReader::new(child.stdout.as_mut().unwrap()).read_line(&mut line).unwrap();
        let said: Value = serde_json::from_str(line.trim()).unwrap_or_else(|_| {
            let mut err = String::new();
            child.stderr.take().unwrap().read_to_string(&mut err).unwrap();
            panic!("no start line: {line:?} / {err}")
        });
        (child, said)
    }
}

fn wait_end(child: &mut Child, secs: u64) -> Option<std::process::ExitStatus> {
    let until = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < until {
        if let Some(status) = child.try_wait().unwrap() { return Some(status); }
        std::thread::sleep(Duration::from_millis(50));
    }
    None
}

fn alive(pid: &str) -> bool { Command::new("/bin/kill").args(["-0", pid.trim()]).stderr(Stdio::null()).status().map(|s| s.success()).unwrap_or(false) }

fn gone_soon(pid: &str) -> bool {
    let until = Instant::now() + Duration::from_secs(5);
    while Instant::now() < until {
        if !alive(pid) { return true; }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

/// A stand-in for the runner's web side on the port the helper chose. It answers one request.
fn listen_as_runner(port: u64, password: &str) -> std::thread::JoinHandle<(String, String)> {
    listen_and_say(TcpListener::bind(("127.0.0.1", port as u16)).unwrap(), password, vec![json!({ "content": "hello from here" })])
}

/// A free port that stays taken by its listener, so no other test can get it in between.
fn free_listener() -> (TcpListener, u16) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    (listener, port)
}

/// Answers on `listener` with these messages, one per request; gives the last request.
fn listen_and_say(listener: TcpListener, password: &str, messages: Vec<Value>) -> std::thread::JoinHandle<(String, String)> {
    let want = format!("Bearer {password}");
    std::thread::spawn(move || messages.into_iter().map(|message| answer_one(&listener, &want, message)).last().unwrap())
}

fn answer_one(listener: &TcpListener, want: &str, message: Value) -> (String, String) {
    let (mut stream, _) = listener.accept().unwrap();
    let mut data = Vec::new();
    let mut buf = [0u8; 4096];
    let end = loop {
        let n = stream.read(&mut buf).unwrap();
        data.extend_from_slice(&buf[..n]);
        if let Some(i) = data.windows(4).position(|w| w == b"\r\n\r\n") { break i + 4; }
    };
    let head = String::from_utf8_lossy(&data[..end]).to_string();
    let len: usize = head.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse().unwrap())).unwrap_or(0);
    while data.len() < end + len { let n = stream.read(&mut buf).unwrap(); data.extend_from_slice(&buf[..n]); }
    let body = String::from_utf8_lossy(&data[end..]).to_string();
    let ok = head.lines().any(|l| l.eq_ignore_ascii_case(&format!("authorization: {want}")));
    let (code, reply) = if ok { (200, json!({ "choices": [{ "message": message }] }).to_string()) } else { (401, "{}".to_string()) };
    let _ = write!(stream, "HTTP/1.1 {code} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}", reply.len());
    (head, body)
}

#[test]
fn the_runner_is_only_reachable_from_this_mac_with_its_password() {
    let rig = rig();
    let (mut helper, said) = rig.serve(&[("LEKO_TEST_SECRET", "do-not-pass-on")]);
    assert_eq!(said["ok"], true);
    let port = said["port"].as_u64().unwrap();
    // The command line: loopback, no web page, no password, none of the extra pages.
    let calls = rig.note("args.log");
    let args: Vec<&str> = calls.lines().collect();
    let after = |flag: &str| args[args.iter().position(|a| *a == flag).unwrap() + 1];
    assert_eq!((after("--host"), after("--port")), ("127.0.0.1", port.to_string().as_str()));
    assert_eq!(after("-m"), rig.lab.tmp.path().join("m.gguf").to_str().unwrap());
    for needed in ["--no-ui", "--offline", "--no-slots", "--sleep-idle-seconds", "-np"] { assert!(args.contains(&needed), "{needed}"); }
    for banned in ["--api-key", "--props", "--metrics", "--tools", "--agent", "0.0.0.0", "--host=0.0.0.0"] { assert!(!args.contains(&banned), "{banned}"); }
    // The password is in the environment of the runner only, and the rest of the environment is not.
    let password = rig.note("key.log").trim().to_string();
    assert_eq!(password.len(), 48);
    assert!(!calls.contains(&password), "the password is on the command line");
    assert!(!rig.note("env.log").contains("LEKO_TEST_SECRET"), "the environment was passed on");
    // The record is private and holds the same port and password.
    assert_eq!(std::fs::metadata(rig.record()).unwrap().permissions().mode() & 0o777, 0o600);
    let record: Value = serde_json::from_str(&std::fs::read_to_string(rig.record()).unwrap()).unwrap();
    assert_eq!((record["port"].as_u64(), record["password"].as_str()), (Some(port), Some(password.as_str())));
    // `ask` sends the password, asks for no thinking and prints the answer.
    let seen = listen_as_runner(port, &password);
    let out = rig.lab.run(&["ask", &rig.id], None, &[], "say hello");
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert_eq!(json_out(&out)["result"], "hello from here");
    let (head, body) = seen.join().unwrap();
    assert!(head.starts_with("POST /v1/chat/completions "), "{head}");
    let sent: Value = serde_json::from_str(&body).unwrap();
    assert_eq!((sent["chat_template_kwargs"]["enable_thinking"].clone(), sent["messages"][0]["content"].as_str()), (false.into(), Some("say hello")));
    // A wrong password is refused by the runner, so `ask` fails and says so in one line.
    let mut wrong = record.clone();
    wrong["password"] = json!("not-the-password");
    std::fs::write(rig.record(), wrong.to_string()).unwrap();
    let seen = listen_as_runner(port, &password);
    let out = rig.lab.run(&["ask", &rig.id], None, &[], "again");
    assert!(!out.status.success() && text(&out.stderr).trim().lines().count() == 1);
    seen.join().unwrap();
    // Closing the input ends the runner and removes the record.
    let pid = rig.note("pid");
    drop(helper.stdin.take());
    assert_eq!(wait_end(&mut helper, 8).map(|s| s.success()), Some(true));
    assert!(gone_soon(&pid), "the runner is still running");
    assert!(!rig.record().exists());
}

#[test]
fn the_runner_ends_on_every_way_out_and_a_leftover_is_ended_only_when_it_is_ours() {
    // TERM ends it.
    let rig1 = rig();
    let (mut helper, _) = rig1.serve(&[]);
    let pid = rig1.note("pid");
    Command::new("/bin/kill").args(["-TERM", &helper.id().to_string()]).status().unwrap();
    assert!(wait_end(&mut helper, 8).is_some(), "TERM did not end the helper");
    assert!(gone_soon(&pid) && !rig1.record().exists());
    // A runner that exits by itself ends the helper with a failure and removes the record.
    let rig2 = rig();
    std::fs::write(rig2.dir().join("short-life"), "").unwrap();
    let (mut helper, _) = rig2.serve(&[]);
    assert_eq!(wait_end(&mut helper, 10).map(|s| s.code()), Some(Some(1)));
    assert!(!rig2.record().exists());
    // A taken port or a first start that fails is tried again.
    let rig3 = rig();
    std::fs::write(rig3.dir().join("fail-first"), "").unwrap();
    let (mut helper, said) = rig3.serve(&[]);
    assert_eq!(said["ok"], true);
    assert_eq!(rig3.note("args.log").matches("--call--").count(), 2);
    drop(helper.stdin.take());
    assert!(wait_end(&mut helper, 8).is_some());
    // A helper that is killed hard leaves its runner; `sweep` ends it, and only it.
    let rig4 = rig();
    let (mut helper, _) = rig4.serve(&[]);
    let leftover = rig4.note("pid");
    helper.kill().unwrap();
    let _ = helper.wait();
    assert!(alive(&leftover), "the runner should outlive a killed helper");
    let said = json_out(&rig4.lab.run(&["sweep"], None, &["--llama-server", rig4.runner.to_str().unwrap()], ""));
    assert_eq!(said["ended"], true);
    assert!(gone_soon(&leftover) && !rig4.record().exists());
    // A record that points at some other program is removed but that program is left alone.
    let stranger = Command::new("/bin/sleep").arg("30").spawn().unwrap();
    let mut stranger = stranger;
    let fake = json!({ "id": rig4.id, "port": 1, "password": "x", "runner_pid": stranger.id(), "program": rig4.runner.to_str().unwrap() });
    std::fs::write(rig4.record(), fake.to_string()).unwrap();
    let said = json_out(&rig4.lab.run(&["sweep"], None, &[], ""));
    assert_eq!(said["ended"], false);
    assert!(stranger.try_wait().unwrap().is_none(), "a program that is not ours was ended");
    assert!(!rig4.record().exists());
    stranger.kill().unwrap();
    let _ = stranger.wait();
}

#[test]
fn the_local_words_print_usage_and_report_a_missing_runner() {
    let rig = rig();
    let usage = |words: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_leko-model-ask")).args(words).env_clear().output().unwrap();
        (out.status.code(), text(&out.stderr))
    };
    for words in [&["serve"][..], &["serve", "a", "b"], &["look"], &["sweep", "x"], &["serve", "own-x", "--llama-server", "/bin/sh"], &["look", "a/b", "--hub-url", "http://127.0.0.1:1"]] {
        let (code, said) = usage(words);
        assert_eq!(code, Some(2), "{words:?}");
        assert!(said.contains("usage:") && said.contains("serve <id>") && said.contains("look <name>") && said.contains("sweep"), "{said}");
    }
    // No runner program: one line, a reason, a failure code, and no process left.
    let started = Instant::now();
    let none = rig.lab.tmp.path().join("nowhere").join("llama-server");
    let plain = rig.lab.tmp.path().join("plain-file");
    std::fs::write(&plain, "x").unwrap();
    for path in [none, plain] {
        let out = rig.lab.run(&["serve", &rig.id], None, &["--llama-server", path.to_str().unwrap()], "");
        assert_eq!(out.status.code(), Some(1));
        assert_eq!(json_out(&out)["why"], "no_runner");
        assert_eq!(text(&out.stderr).trim().lines().count(), 1, "{}", text(&out.stderr));
    }
    let out = rig.lab.run(&["serve", "own-nothing"], None, &["--llama-server", rig.runner.to_str().unwrap()], "");
    assert_eq!(json_out(&out)["why"], "unknown_model");
    assert!(!rig.record().exists());
    // `ask` with nothing running, or with a record of a runner that is gone, fails in one line.
    let short = ["--timeout-ms", "400"];
    let gone = json!({ "id": rig.id, "port": 9, "password": "x", "runner_pid": 999_999, "program": "x" });
    for record in [None, Some(gone)] {
        if let Some(r) = record { std::fs::write(rig.record(), r.to_string()).unwrap(); }
        let out = rig.lab.run(&["ask", &rig.id], None, &short, "hello");
        assert_eq!(out.status.code(), Some(1));
        assert!(text(&out.stderr).contains("is not running") && text(&out.stderr).trim().lines().count() == 1, "{}", text(&out.stderr));
    }
    assert!(started.elapsed() < Duration::from_secs(10), "the missing runner was waited for");
}

#[test]
fn a_request_with_tools_is_passed_on_and_the_calls_come_back_in_the_shape_every_model_uses() {
    let rig = rig();
    let call = |name: &str, arguments: Value| json!({ "type": "function", "function": { "name": name, "arguments": arguments } });
    let made = json!({ "sites": ["x.com"], "apps": [], "name": null, "always": false, "minutes": 0, "days": ["sat", "sun"], "start": "08:00", "end": "12:00" });
    let mut both = made.clone();
    both["always"] = json!(true);
    let clean = json!({ "say": "", "tools": [{ "sites": ["x.com"], "days": ["sat", "sun"], "start": "08:00", "end": "12:00", "tool": "add_rule" }] });
    let off = json!({ "say": "One moment.", "tools": [{ "rule": "yt", "on": false, "tool": "turn_rule" }] });
    let answers = [
        // Empty keys, `always` false and `minutes` 0 count as not given; `on` false is a real value.
        (json!({ "content": null, "tool_calls": [call("add_rule", json!(made.to_string()))] }), Some(clean.to_string())),
        // Written out hours win over an `always` beside them.
        (json!({ "content": "", "tool_calls": [call("add_rule", both)] }), Some(clean.to_string())),
        (json!({ "content": "One moment.", "tool_calls": [call("turn_rule", json!({ "rule": "yt", "on": false }))] }), Some(off.to_string())),
        (json!({ "content": "You have one rule.", "tool_calls": [] }), Some("You have one rule.".to_string())),
        // Nothing, a call cut off halfway and a call left in the text are no answer.
        (json!({ "content": "" }), None),
        (json!({ "content": "", "tool_calls": [call("turn_rule", json!("{\"rule\":"))] }), None),
        (json!({ "content": "<tool_call>{\"name\":\"turn_rule\"}" }), None),
    ];
    let own = json!({ "messages": [{ "role": "system", "content": "how" }, { "role": "user", "content": "hi" }], "tools": [{ "type": "function" }] });
    // Asked once more after no answer: the second one counts, and twice nothing is reported.
    let nothing = || json!({ "content": "" });
    let mut talks: Vec<(Vec<Value>, Option<String>)> = vec![(vec![nothing(), json!({ "content": "Fine." })], Some("Fine.".to_string()))];
    talks.extend(answers.into_iter().map(|(message, want)| (if want.is_some() { vec![message] } else { vec![message, nothing()] }, want)));
    for (message, want) in talks {
        let (listener, port) = free_listener();
        let record = json!({ "id": rig.id, "port": port, "password": "pw", "runner_pid": std::process::id(), "program": "x" });
        std::fs::write(rig.record(), record.to_string()).unwrap();
        let seen = listen_and_say(listener, "pw", message.clone());
        let out = rig.lab.run(&["ask", &rig.id], None, &[], &own.to_string());
        let sent: Value = serde_json::from_str(&seen.join().unwrap().1).unwrap();
        assert_eq!((&sent["messages"], &sent["tools"]), (&own["messages"], &own["tools"]));
        assert_eq!(sent["chat_template_kwargs"]["enable_thinking"], true);
        match want {
            Some(want) => assert_eq!(json_out(&out)["result"], want.as_str(), "{message:?}"),
            None => assert!(!out.status.success() && text(&out.stderr).contains("gave no answer"), "{message:?}"),
        }
    }
}

#[test]
fn a_message_right_after_the_pick_waits_for_the_runner_that_is_starting() {
    let rig = rig();
    let (listener, port) = free_listener();
    let seen = listen_and_say(listener, "pw", vec![json!({ "content": "hello from here" })]);
    let late = json!({ "id": rig.id, "port": port, "password": "pw", "runner_pid": std::process::id(), "program": "x" });
    let path = rig.record();
    let writer = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(1500));
        std::fs::write(path, late.to_string()).unwrap();
    });
    let out = rig.lab.run(&["ask", &rig.id], None, &[], "hello");
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert_eq!(json_out(&out)["result"], "hello from here");
    writer.join().unwrap();
    seen.join().unwrap();
}
