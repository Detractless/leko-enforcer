use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use leko_daemon::evaluate::DaemonService;
use leko_daemon::policy::{default_handoff_path, default_settings_path, HandoffDebouncer};
use leko_daemon::server::{build_router, AppState};
use leko_daemon::workers::{WorkerConfig, WorkerPool};

fn parse_port(args: &[String]) -> Result<u16, String> {
    let mut port: u16 = std::env::var("LEKO_DAEMON_PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(8765);
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--help" | "-h" => return Err("usage: leko-daemon [--port PORT]".to_string()),
            "--port" => {
                i += 1;
                let raw = args.get(i).ok_or("missing value for --port")?;
                port = raw.parse::<u16>().map_err(|_| format!("invalid port: {raw}"))?;
            }
            other => return Err(format!("unknown argument: {other}")),
        }
        i += 1;
    }
    Ok(port)
}

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let port = match parse_port(&args) {
        Ok(p) => p,
        Err(msg) => {
            eprintln!("{msg}");
            return ExitCode::from(2);
        }
    };

    let runtime_dir = std::env::var_os("WAE_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("data/runtime"));
    let rules_path = std::env::var_os("LEKO_RULES_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|| leko_core::store::rules_path_in(&leko_core::store::default_pill_config_dir()));

    let workers = WorkerPool::new(WorkerConfig::default());
    let state = Arc::new(AppState {
        port,
        settings_path: default_settings_path(),
        handoff_path: default_handoff_path(),
        handoff: HandoffDebouncer::default(),
        service: DaemonService::new(workers, runtime_dir, Some(rules_path)),
    });

    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let listener = match tokio::net::TcpListener::bind(addr).await {
        Ok(l) => l,
        Err(e) => {
            eprintln!("error: failed to bind {addr}: {e}");
            return ExitCode::from(1);
        }
    };
    println!("{{\"status\":\"listening\",\"port\":{port}}}");
    if let Err(e) = axum::serve(listener, build_router(state)).await {
        eprintln!("error: server failed: {e}");
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}
