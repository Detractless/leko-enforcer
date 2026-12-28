//! Starts the daemon's web server for a test. A test file includes this file as a module.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use leko_daemon::evaluate::DaemonService;
use leko_daemon::policy::HandoffDebouncer;
use leko_daemon::server::{build_router, AppState};
use leko_daemon::workers::{WorkerConfig, WorkerPool};

/// Serves the daemon on a free local port and returns its base address. The rules are read from
/// `settings_path`; the page log goes to `dir/runtime`; the model program is a missing file, so
/// no model is ever started.
pub async fn serve(settings_path: PathBuf, dir: &Path) -> String {
    let cfg = WorkerConfig { glide_bin: dir.join("missing-glide"), glide_warm_file: None, idle_timeout: Duration::from_secs(60), ..WorkerConfig::default() };
    let service = DaemonService::new(WorkerPool::new(cfg), dir.join("runtime"), None);
    let state = Arc::new(AppState { port: 0, settings_path, handoff_path: dir.join("block-handoff.json"), handoff: HandoffDebouncer::default(), service });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, build_router(state)).await;
    });
    format!("http://{addr}")
}
