//! What the worker does on the web: time limits, the hosts it may reach, what it believes and
//! what it sends. The server is always a loopback address written in the test.

use std::time::{Duration, Instant};

use crate::fixture_model::{dead_address, start_hung, wait_with_limit, Fixture, WEIGHTS};
use crate::test_server::{Reply, Server};
use crate::{code, stderr};

#[test]
fn a_dead_or_stalled_server_ends_with_code_4_inside_the_time_limits() {
    // Nothing listens: the connection is refused at once.
    let dead = Fixture::new(2000, &[]);
    let start = Instant::now();
    let out = dead.run(&dead_address(), &[]);
    assert_eq!(code(&out), 4, "{}", stderr(&out));
    assert!(start.elapsed() < Duration::from_secs(15), "{:?}", start.elapsed());
    assert!(dead.partial().is_dir() && !dead.final_dir().exists(), "the side folder is kept");

    // A server that takes the request and never answers, and one that stops in the middle of a
    // file: both end after the 30 second wait, not before it and not long after.
    let silent = Fixture::new(60_000, &[]);
    let quiet = Server::start(Vec::new(), |_| Reply::Hang);
    let mid = Fixture::new(60_000, &[]);
    let (mut mid_child, _mid_server) = start_hung(&mid, 10_000);
    let start = Instant::now();
    let mut silent_child = silent.command(&quiet.url, &[]).spawn().unwrap();
    // The inputs stay open, so only the 30 second wait can end the runs.
    let (_keep_a, _keep_b) = (silent_child.stdin.take(), mid_child.stdin.take());
    let out = wait_with_limit(silent_child, Duration::from_secs(60));
    let waited = start.elapsed();
    assert_eq!(code(&out), 4, "{}", stderr(&out));
    assert!((Duration::from_secs(29)..Duration::from_secs(40)).contains(&waited), "{waited:?}");
    assert_eq!(stderr(&out).trim().lines().count(), 1);
    assert!(silent.partial().is_dir() && !silent.final_dir().exists());
    let out = wait_with_limit(mid_child, Duration::from_secs(60));
    assert_eq!(code(&out), 4, "{}", stderr(&out));
    assert_eq!(std::fs::metadata(mid.partial().join(WEIGHTS)).unwrap().len(), 10_000, "the part stays for the next run");
    assert!(!mid.final_dir().exists());
}

#[test]
fn only_hugging_face_hosts_and_a_loopback_test_address_are_ever_contacted() {
    let fixture = Fixture::new(2000, &[]);
    let server = Server::serving(fixture.served(), true);
    // Any base address that is not loopback http is a usage error, and no folder is made.
    for base in ["https://huggingface.co", "http://huggingface.co", "https://127.0.0.1:9", "http://example.com", "ftp://127.0.0.1", "http://127.0.0.1.example.com", "not a url"] {
        let out = fixture.run(base, &[]);
        assert_eq!(code(&out), 2, "{base}: {}", stderr(&out));
    }
    // The list file is taken only together with a loopback base address.
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_leko-model-fetch")).arg("tiny").arg("--catalog").arg(fixture.catalog()).arg("--models-dir").arg(fixture.models()).stdin(std::process::Stdio::piped()).output().unwrap();
    assert_eq!(code(&out), 2);
    assert!(!fixture.models().exists());
    assert_eq!(server.connections(), 0);

    // A redirect to an address that is not allowed is not followed: the other server sees nothing.
    let decoy = Server::serving(fixture.served(), true);
    let decoy_port = decoy.url.trim_start_matches("http://").to_string();
    for target in [format!("https://{decoy_port}/x"), "https://example.com/x".to_string(), "https://huggingface.co.evil.test/x".to_string(), "ftp://127.0.0.1/x".to_string()] {
        let to = target.clone();
        let redirecting = Server::start(Vec::new(), move |_| Reply::Redirect(to.clone()));
        let fresh = Fixture::new(2000, &[]);
        let out = fresh.run(&redirecting.url, &[]);
        assert_eq!(code(&out), 4, "{target}: {}", stderr(&out));
        assert!(!fresh.final_dir().exists());
    }
    assert_eq!(decoy.connections(), 0, "no redirect reached the other server");

    // A redirect inside the loopback test address is followed, so the download itself works.
    let other_url = server.url.clone();
    let leading = Server::start(Vec::new(), move |req| Reply::Redirect(format!("{other_url}{}", req.path)));
    let out = fixture.run(&leading.url, &[]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert!(server.hits() > 0 && fixture.final_dir().is_dir());
}

#[test]
fn an_oversized_reply_or_an_error_page_fails_the_check() {
    // Bytes without end: the worker cuts the file off and ends with code 5 in a short time.
    let endless = Fixture::new(30_000, &[]);
    let (path, files) = (endless.path_of(WEIGHTS), endless.served());
    let server = Server::start(Vec::new(), move |req| {
        if req.path == path { Reply::Endless(vec![1u8; 100]) }
        else { Reply::File { body: files.iter().find(|(p, _)| *p == req.path).unwrap().1.clone(), honor_range: true } }
    });
    let start = Instant::now();
    let out = endless.run(&server.url, &[]);
    assert_eq!(code(&out), 5, "{}", stderr(&out));
    assert!(start.elapsed() < Duration::from_secs(20));
    assert!(!endless.final_dir().exists());
    assert!(std::fs::metadata(endless.partial().join(WEIGHTS)).map(|m| m.len() <= 30_000).unwrap_or(true), "never more than the list says");

    // A sign-in page with code 200 and an error page with code 404 both fail.
    for (status, page) in [(200u16, "<html>please sign in</html>"), (404, "<html>not found</html>")] {
        let fresh = Fixture::new(30_000, &[]);
        let page = page.to_string();
        let server = Server::start(Vec::new(), move |_| if status == 200 { Reply::File { body: page.clone().into_bytes(), honor_range: true } } else { Reply::Status(status, page.clone()) });
        let out = fresh.run(&server.url, &[]);
        assert_eq!(code(&out), 5, "{status}: {}", stderr(&out));
        assert!(!fresh.final_dir().exists());
    }

    // File names come only from the list, whatever the server says.
    let named = Fixture::new(2000, &[]);
    let server = Server::start(vec!["Content-Disposition: attachment; filename=\"../../evil.txt\"".to_string()], {
        let files = named.served();
        move |req| Reply::File { body: files.iter().find(|(p, _)| *p == req.path).unwrap().1.clone(), honor_range: true }
    });
    assert_eq!(code(&named.run(&server.url, &[])), 0);
    let mut names: Vec<String> = Fixture::snapshot(named.tmp.path()).iter().map(|(p, _, _)| p.strip_prefix(named.tmp.path()).unwrap().display().to_string()).collect();
    names.sort();
    let mut expected: Vec<String> = named.files.iter().map(|(n, _)| format!("models/tiny-route/{n}")).collect();
    expected.push("catalog.toml".to_string());
    expected.sort();
    assert_eq!(names, expected);
}

#[test]
fn requests_carry_a_plain_client_name_and_nothing_about_the_user() {
    let fixture = Fixture::new(2000, &[]);
    let files = fixture.served();
    let server = Server::start(vec!["Set-Cookie: session=abc".to_string()], move |req| Reply::File { body: files.iter().find(|(p, _)| *p == req.path).unwrap().1.clone(), honor_range: true });
    assert_eq!(code(&fixture.run(&server.url, &[])), 0);
    let requests = server.requests();
    assert!(requests.len() >= 4);
    let me = [std::env::var("USER").unwrap_or_default(), std::env::var("HOME").unwrap_or_default(), String::from_utf8_lossy(&std::process::Command::new("hostname").output().unwrap().stdout).trim().to_string()];
    for req in &requests {
        assert_eq!(req.header("user-agent"), Some("leko-model-fetch"), "{}", req.path);
        for (name, value) in &req.headers {
            assert!(["host", "user-agent", "accept", "range"].contains(&name.as_str()), "unexpected header {name}");
            assert!(me.iter().all(|m| m.len() < 3 || !value.contains(m.as_str())), "{name}: {value}");
        }
        assert!(req.header("authorization").is_none() && req.header("cookie").is_none() && req.header("referer").is_none());
        assert!(!req.path.contains('?'), "no query about the user");
    }
}
