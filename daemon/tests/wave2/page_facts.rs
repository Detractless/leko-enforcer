//! AC-001 to AC-005: the Rust page facts line, its goldens, the glide input it makes, no
//! node or other runtime process, and its speed.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use leko_daemon::evaluate::glide_input_for;
use leko_daemon::page_facts::page_facts_line;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use super::mock_glide::{request, MockGlide};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

struct Golden {
    name: String,
    url: String,
    html: String,
    html_chars: usize,
    expected_stdout: String,
}

fn goldens() -> (Value, Vec<Golden>) {
    let raw = fs::read_to_string(repo_root().join("daemon/tests/data/page_facts_golden.json")).unwrap();
    let file: Value = serde_json::from_str(&raw).unwrap();
    let cases = file["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|case| Golden {
            name: case["name"].as_str().unwrap().to_string(),
            url: case["url"].as_str().unwrap().to_string(),
            html: case["html"]
                .as_array()
                .unwrap()
                .iter()
                .map(|piece| piece[0].as_str().unwrap().repeat(piece[1].as_u64().unwrap() as usize))
                .collect(),
            html_chars: case["html_chars"].as_u64().unwrap() as usize,
            expected_stdout: case["expected_stdout"].as_str().unwrap().to_string(),
        })
        .collect();
    (file, cases)
}

fn domain_of(url: &str) -> String {
    url::Url::parse(url).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_else(|| "example.com".to_string())
}

#[test]
fn rust_page_facts_match_node_goldens_byte_for_byte() {
    let (_, cases) = goldens();
    let mut drift = Vec::new();
    for case in &cases {
        let line = format!("{}\n", page_facts_line(&case.url, &case.html));
        if line.as_bytes() != case.expected_stdout.as_bytes() {
            drift.push(case.name.clone());
        }
    }
    assert!(drift.is_empty(), "{} of {} cases differ from node: {drift:?}", drift.len(), cases.len());
}

#[test]
fn page_facts_goldens_match_the_extractor_hash_and_cover_edge_cases() {
    let (file, cases) = goldens();
    let script = fs::read(repo_root().join("src/page-regions/extract-single-page.mjs")).unwrap();
    let sha: String = Sha256::digest(&script).iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(file["extractor"], "src/page-regions/extract-single-page.mjs");
    assert_eq!(file["extractor_sha256"], sha.as_str(), "the node extractor changed; regenerate the goldens");
    assert!(cases.len() >= 30, "only {} golden cases", cases.len());
    for case in &cases {
        assert_eq!(case.html.encode_utf16().count(), case.html_chars, "{} html did not rebuild", case.name);
        assert!(case.expected_stdout.ends_with("}\n"), "{} stdout is not one JSON line", case.name);
    }
    let names: Vec<&str> = cases.iter().map(|c| c.name.as_str()).collect();
    let required = [
        "uppercase_script_style",
        "mixed_case_close_tag",
        "unclosed_script",
        "svg_nested_tags",
        "chained_entities",
        "emoji_straddles_cut",
        "js_whitespace_set",
        "u0085_not_whitespace",
        "control_chars_in_title",
        "empty_html",
        "no_title_url_fallback",
        "big_150k_page",
    ];
    let missing: Vec<&str> = required.iter().copied().filter(|n| !names.contains(n)).collect();
    assert!(missing.is_empty(), "golden edge cases missing: {missing:?}");
    let straddle = cases.iter().find(|c| c.name == "emoji_straddles_cut").unwrap();
    assert!(straddle.expected_stdout.contains("\\ud83d\""), "the straddle case must end on a lone surrogate");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn daemon_sends_glide_the_same_input_as_the_node_path() {
    let (_, cases) = goldens();
    let mock = MockGlide::new();
    let service = mock.service_with_nsfw();
    let mut expected = Vec::new();
    for (at, case) in cases.iter().enumerate() {
        let title = if at % 3 == 0 { String::new() } else { format!("Tab {at}") };
        let text = "caller text used only when html is empty, with enough words and enough bytes to pass both bars the glide input uses.";
        let req = request(json!({ "url": case.url, "title": title, "html": case.html, "text": text, "force_evaluate": true }));
        service.evaluate_page(req).await;
        let stdout = if case.html.is_empty() { text.to_string() } else { case.expected_stdout.trim().to_string() };
        let word_count = stdout.split_whitespace().count();
        expected.push(glide_input_for(&title, &domain_of(&case.url), &stdout, word_count));
    }
    let sent: Vec<String> = mock.calls_in_mode("website").iter().map(|c| c["text"].as_str().unwrap().to_string()).collect();
    assert_eq!(sent.len(), cases.len());
    for ((case, want), got) in cases.iter().zip(&expected).zip(&sent) {
        assert_eq!(got, want, "glide input differs for {}", case.name);
    }
    let big = cases.iter().position(|c| c.name == "big_150k_page").unwrap();
    assert_eq!(sent[big].chars().count(), leko_daemon::evaluate::GLIDE_INPUT_MAX_CHARS);
    let empty = cases.iter().position(|c| c.name == "empty_html").unwrap();
    assert!(sent[empty].contains("caller text used only when html is empty"));
}

struct Daemon(Child);

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn marker_script(dir: &Path, name: &str, marks: &Path) {
    let path = dir.join(name);
    fs::write(&path, format!("#!/bin/sh\ntouch '{}/{name}'\nexit 0\n", marks.display())).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn source_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            source_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn evaluate_with_html_starts_no_node_python_or_llama_process() {
    let mut files = Vec::new();
    source_files(&repo_root().join("daemon/src"), &mut files);
    let banned = ["extract-single-page", "WAE_EXTRACT_MJS", "Command::new(\"node\")", "\"node\""];
    for path in &files {
        let text = fs::read_to_string(path).unwrap();
        for word in banned {
            assert!(!text.contains(word), "{} still has {word}", path.display());
        }
    }

    let tmp = tempfile::tempdir().unwrap();
    let (fakes, marks) = (tmp.path().join("fake-bin"), tmp.path().join("marks"));
    fs::create_dir_all(&fakes).unwrap();
    fs::create_dir_all(&marks).unwrap();
    let names = ["node", "nodejs", "python", "python3", "llama", "llama-server", "llama-cli"];
    for name in names {
        marker_script(&fakes, name, &marks);
    }
    marker_script(&fakes, "fake-extract.mjs", &marks);
    let mock = MockGlide::new();
    let nsfw_on = leko_core::domain::pack_rule("nsfw", "adult content", "2026-01-01T00:00:00Z");
    leko_core::store::save(&tmp.path().join("rules.json"), &leko_core::store::NativeStore { version: 1, rules: vec![nsfw_on] }).unwrap();
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let child = Command::new(env!("CARGO_BIN_EXE_leko-daemon"))
        .args(["--port", &port.to_string()])
        .env_clear()
        .env("PATH", format!("{}:/usr/bin:/bin", fakes.display()))
        .env("HOME", tmp.path())
        .env("LEKO_GLIDE_BIN", &mock.bin)
        .env("LEKO_GLIDE_EP", "cpu")
        .env("LEKO_RULES_PATH", tmp.path().join("rules.json"))
        .env("WAE_RUNTIME_DIR", tmp.path().join("runtime"))
        .env("WAE_EXTRACT_MJS", fakes.join("fake-extract.mjs"))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let _daemon = Daemon(child);
    let client = reqwest::Client::new();
    let base = format!("http://127.0.0.1:{port}");
    let up = Instant::now();
    while client.get(format!("{base}/health")).send().await.is_err() {
        assert!(up.elapsed() < Duration::from_secs(20), "daemon did not start");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let (_, cases) = goldens();
    for case in cases.iter().filter(|c| !c.html.is_empty()).take(12) {
        let body = json!({ "url": case.url, "title": "Tab", "html": case.html, "force_evaluate": true });
        let res = client.post(format!("{base}/api/evaluate")).json(&body).send().await.unwrap();
        assert!(res.status().is_success(), "{} failed", case.name);
        let record: Value = res.json().await.unwrap();
        assert_eq!(record["verdict"], "ALLOW");
    }
    assert_eq!(mock.calls_in_mode("website").len(), 12, "every page must reach the mock glide worker");
    let started: Vec<String> = fs::read_dir(&marks).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert!(started.is_empty(), "the daemon started {started:?}");
}

#[test]
fn page_facts_extract_150k_page_under_2ms() {
    let (_, cases) = goldens();
    let big = cases.iter().find(|c| c.name == "big_150k_page").unwrap();
    assert!(big.html.chars().count() >= 150_000);
    let expected = big.expected_stdout.trim_end_matches('\n');
    let mut times = Vec::new();
    for _ in 0..41 {
        let started = Instant::now();
        let line = page_facts_line(&big.url, &big.html);
        times.push(started.elapsed());
        assert_eq!(line, expected);
    }
    times.sort();
    let median = times[times.len() / 2];
    println!("page facts 150k median {:.3} ms (min {:.3} ms)", median.as_secs_f64() * 1e3, times[0].as_secs_f64() * 1e3);
    if cfg!(debug_assertions) {
        return;
    }
    assert!(median < Duration::from_millis(2), "median {median:?} is not under 2 ms");
}
