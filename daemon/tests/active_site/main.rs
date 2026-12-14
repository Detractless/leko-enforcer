//! `GET /api/active-site` (the last judged page, held in memory) and the 5 MB page log.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use leko_daemon::evaluate::DaemonService;
use leko_daemon::policy::HandoffDebouncer;
use leko_daemon::server::{build_router, AppState};
use leko_daemon::workers::{WorkerConfig, WorkerPool};
use serde_json::{json, Value};

struct Daemon {
    base: String,
    runtime: PathBuf,
    client: reqwest::Client,
    _tmp: tempfile::TempDir,
}

async fn start() -> Daemon {
    let tmp = tempfile::tempdir().unwrap();
    let cfg = WorkerConfig {
        glide_bin: tmp.path().join("missing-glide"),
        glide_warm_file: None,
        idle_timeout: Duration::from_secs(60),
        ..WorkerConfig::default()
    };
    let runtime = tmp.path().join("runtime");
    let state = Arc::new(AppState {
        port: 0,
        settings_path: tmp.path().join("settings.zip"),
        handoff_path: tmp.path().join("block-handoff.json"),
        handoff: HandoffDebouncer::default(),
        service: DaemonService::new(WorkerPool::new(cfg), runtime.clone(), None),
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, build_router(state)).await;
    });
    Daemon { base: format!("http://{addr}"), runtime, client: reqwest::Client::new(), _tmp: tmp }
}

impl Daemon {
    async fn active_site(&self) -> Value {
        let reply = self.client.get(format!("{}/api/active-site", self.base)).send().await.unwrap();
        assert_eq!(reply.status(), 200);
        reply.json().await.unwrap()
    }

    async fn judge(&self, url: &str, title: &str, is_test: bool) {
        let body = json!({ "url": url, "title": title, "text": format!("page text for {title}"), "is_test": is_test });
        let reply = self.client.post(format!("{}/api/evaluate", self.base)).json(&body).send().await.unwrap();
        assert_eq!(reply.status(), 200, "evaluate {url}");
    }
}

#[tokio::test]
async fn active_site_reports_the_last_evaluated_domain_without_expiring() {
    let daemon = start().await;
    assert_eq!(daemon.active_site().await, json!({ "domain": null }), "before any page");

    daemon.judge("https://www.YouTube.com/watch?v=abc", "A video", false).await;
    let first = daemon.active_site().await;
    assert_eq!(first["domain"], "youtube.com", "www is removed and the name is lowercase");
    let seen_at = first["seen_at"].as_u64().expect("seen_at is unix milliseconds");
    assert!(seen_at > 1_700_000_000_000, "{seen_at} is not unix milliseconds");

    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(daemon.active_site().await, first, "the domain does not expire with age");

    for url in ["chrome://settings", "about:blank", "file:///Users/me/notes.html"] {
        daemon.judge(url, "Not a web page", false).await;
        assert_eq!(daemon.active_site().await, first, "{url} is never stored");
    }
    daemon.judge("https://news.ycombinator.com/item?id=1", "A test page", true).await;
    assert_eq!(daemon.active_site().await, first, "a test request is not a page the user is on");

    daemon.judge("https://old.reddit.com/r/rust", "A thread", false).await;
    let second = daemon.active_site().await;
    assert_eq!(second["domain"], "old.reddit.com", "a newer page replaces the old one");
    assert!(second["seen_at"].as_u64().unwrap() >= seen_at);
}

fn lines(path: &Path) -> usize {
    std::fs::read_to_string(path).unwrap().lines().filter(|line| !line.trim().is_empty()).count()
}

#[tokio::test]
async fn the_page_log_rotates_at_five_mb_and_keeps_one_old_copy() {
    let daemon = start().await;
    std::fs::create_dir_all(&daemon.runtime).unwrap();
    let log = daemon.runtime.join("evaluations.jsonl");
    let old_copy = daemon.runtime.join("evaluations.1.jsonl");
    let filler = format!("{{\"url\":\"https://filler.example/{}\"}}\n", "x".repeat(1000));
    let mut big = String::new();
    while big.len() <= 5 * 1024 * 1024 {
        big.push_str(&filler);
    }
    std::fs::write(&log, &big).unwrap();
    std::fs::write(&old_copy, "an older copy that must be replaced\n").unwrap();

    daemon.judge("https://one.example/a", "First page", false).await;
    let rotated = std::fs::read_to_string(&old_copy).unwrap();
    assert_eq!(rotated, big, "the full log became evaluations.1.jsonl and the older copy is gone");
    assert_eq!(lines(&log), 1, "a new evaluations.jsonl was started");
    assert!(std::fs::read_to_string(&log).unwrap().contains("one.example"));

    daemon.judge("https://two.example/b", "Second page", false).await;
    assert_eq!(lines(&log), 2, "a small log is appended to, not rotated");
    assert_eq!(std::fs::read_to_string(&old_copy).unwrap(), big, "the kept copy does not change");
    assert!(!daemon.runtime.join("evaluations.2.jsonl").exists(), "only one old copy is kept");
}
