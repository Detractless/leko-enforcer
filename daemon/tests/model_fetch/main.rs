//! The model download worker `leko-model-fetch`, run as a real program against a web server on a
//! loopback address that the tests write. No test reaches the internet, and every folder is a
//! temporary one: the real models folder is never named.

mod added_entry;
mod download_steps;
mod fixture_model;
mod network_checks;
mod test_server;

use std::process::Output;

use fixture_model::{start_hung, Fixture, FOLDER, WEIGHTS};
use serde_json::Value;
use test_server::Server;

pub fn code(out: &Output) -> i32 { out.status.code().unwrap_or(-1) }
pub fn stdout(out: &Output) -> String { String::from_utf8_lossy(&out.stdout).to_string() }
pub fn stderr(out: &Output) -> String { String::from_utf8_lossy(&out.stderr).to_string() }

/// Checks the stream rules: stdout holds only JSON progress lines; stderr holds at most one line.
fn assert_streams(out: &Output, error_expected: bool) {
    for line in stdout(out).lines() {
        let v: Value = serde_json::from_str(line).unwrap_or_else(|_| panic!("not a progress line: {line}"));
        let keys: Vec<&str> = v.as_object().unwrap().keys().map(|k| k.as_str()).collect();
        assert_eq!(keys.len(), 4, "{line}");
        assert!(v["id"].is_string() && v["percent"].is_u64() && v["done"].is_u64() && v["total"].is_u64(), "{line}");
    }
    let err = stderr(out);
    assert_eq!(err.trim().lines().count(), if error_expected { 1 } else { 0 }, "stderr: {err:?}");
}

#[test]
fn wrong_arguments_print_usage_and_exit_2_and_write_nothing() {
    let fixture = Fixture::new(1000, &[]);
    let server = Server::serving(fixture.served(), true);
    let before = Fixture::snapshot(fixture.tmp.path());
    let (models, catalog) = (fixture.models().display().to_string(), fixture.catalog().display().to_string());
    let given = ["--models-dir", models.as_str(), "--base-url", server.url.as_str(), "--catalog", catalog.as_str()];
    let bad: Vec<Vec<&str>> = vec![
        given.to_vec(),
        [&["--bogus"][..], &given].concat(),
        [&["tiny", "--bogus"][..], &given].concat(),
        [&["tiny", "other"][..], &given].concat(),
        [&["nonexistent"][..], &given].concat(),
        [&["tiny", "--free-mb", "many"][..], &given].concat(),
        vec!["tiny", "--models-dir"],
        vec![],
    ];
    for args in bad {
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_leko-model-fetch")).args(&args).stdin(std::process::Stdio::piped()).output().unwrap();
        assert_eq!(code(&out), 2, "{args:?}: {}", stderr(&out));
        assert!(stderr(&out).contains("usage:"), "{args:?}: {}", stderr(&out));
        assert!(stdout(&out).is_empty(), "{args:?}");
    }
    assert_eq!(server.hits(), 0, "no request for a usage error");
    assert!(!fixture.models().exists(), "the models folder was not made");
    assert_eq!(Fixture::snapshot(fixture.tmp.path()), before, "nothing was written");
}

#[test]
fn progress_is_json_on_stdout_errors_are_plain_on_stderr_and_each_end_has_its_code() {
    let weights = 50_000;
    // 0: ready. The last line says everything is in place.
    let fixture = Fixture::new(weights, &[]);
    let server = Server::serving(fixture.served(), true);
    let out = fixture.run(&server.url, &[]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_streams(&out, false);
    let last: Value = serde_json::from_str(stdout(&out).lines().last().unwrap()).unwrap();
    assert_eq!((last["id"].as_str(), last["percent"].as_u64()), (Some("tiny"), Some(100)));
    assert_eq!(last["done"], last["total"]);
    // 2: usage.
    let out = fixture.command(&server.url, &["--free-mb", "x"]).output().unwrap();
    assert_eq!(code(&out), 2);
    assert_streams(&out, true);
    // 3: no space.
    let fresh = Fixture::new(weights, &[]);
    let out = fresh.run(&server.url, &["--free-mb", "1000"]);
    assert_eq!(code(&out), 3, "{}", stderr(&out));
    assert_streams(&out, true);
    // 4: network. Nothing listens at the address.
    let out = fresh.run(&fixture_model::dead_address(), &[]);
    assert_eq!(code(&out), 4, "{}", stderr(&out));
    assert_streams(&out, true);
    // 5: check failed. The weights have the right size and the wrong bytes.
    let (path, mut wrong) = (fresh.path_of(WEIGHTS), fresh.body(WEIGHTS));
    wrong[0] ^= 0xff;
    let mut served = fresh.served();
    served.iter_mut().find(|(p, _)| *p == path).unwrap().1 = wrong;
    let out = fresh.run(&Server::serving(served, true).url, &[]);
    assert_eq!(code(&out), 5, "{}", stderr(&out));
    assert_streams(&out, true);
    // 6: stopped, by closing the input.
    let stopped = Fixture::new(weights, &[]);
    let (mut child, _hung) = start_hung(&stopped, 20_000);
    drop(child.stdin.take());
    let out = fixture_model::wait_with_limit(child, std::time::Duration::from_secs(20));
    assert_eq!(code(&out), 6, "{}", stderr(&out));
    assert_streams(&out, true);
}

#[test]
fn a_second_run_downloads_nothing_and_a_run_after_a_stop_resumes() {
    let fixture = Fixture::new(200_000, &[]);
    let server = Server::serving(fixture.served(), true);
    assert_eq!(code(&fixture.run(&server.url, &[])), 0);
    let (hits, before) = (server.hits(), Fixture::snapshot(&fixture.final_dir()));
    assert_eq!(hits, 4, "one request per file");
    // A second run for a model that is ready: code 0, no request, no change.
    let again = fixture.run(&server.url, &[]);
    assert_eq!(code(&again), 0, "{}", stderr(&again));
    assert_eq!(server.hits(), hits);
    assert_eq!(Fixture::snapshot(&fixture.final_dir()), before);
    assert!(!fixture.partial().exists());

    // A run that is stopped halfway through the weights, then run again.
    let half = 100_000;
    let stopped = Fixture::new(200_000, &[]);
    let (mut child, hung) = start_hung(&stopped, half);
    drop(child.stdin.take());
    let out = fixture_model::wait_with_limit(child, std::time::Duration::from_secs(20));
    assert_eq!(code(&out), 6);
    assert_eq!(std::fs::metadata(stopped.partial().join(WEIGHTS)).unwrap().len(), half as u64);
    assert!(!stopped.final_dir().exists());
    assert!(hung.hits() >= 1);
    let resume_server = Server::serving(stopped.served(), true);
    let out = stopped.run(&resume_server.url, &[]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let reqs = resume_server.requests();
    let weights_req = reqs.iter().find(|r| r.path == stopped.path_of(WEIGHTS)).unwrap();
    assert_eq!(weights_req.header("range"), Some(format!("bytes={half}-").as_str()), "goes on from the bytes on disk");
    assert_eq!(std::fs::read(stopped.final_dir().join(WEIGHTS)).unwrap(), stopped.body(WEIGHTS));
    assert!(stopped.models().join(FOLDER).is_dir() && !stopped.partial().exists());
    // Files that were already whole before the stop are not asked for again.
    assert!(reqs.iter().filter(|r| r.path != stopped.path_of(WEIGHTS)).all(|r| r.path.ends_with("manifest.json")), "{:?}", reqs.iter().map(|r| &r.path).collect::<Vec<_>>());
}
