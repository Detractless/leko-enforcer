//! Waits for a stop: the stop signal (SIGTERM) or the input closing.

use tokio::io::AsyncReadExt;
use tokio::signal::unix::{signal, SignalKind};

async fn input_closed() {
    let mut stdin = tokio::io::stdin();
    let mut buf = [0u8; 64];
    loop {
        match stdin.read(&mut buf).await {
            Ok(0) | Err(_) => return,
            Ok(_) => {}
        }
    }
}

/// Finishes when the worker should stop.
pub async fn stop_asked() {
    let mut term = match signal(SignalKind::terminate()) { Ok(s) => s, Err(_) => { input_closed().await; return; } };
    tokio::select! {
        _ = term.recv() => {}
        _ = input_closed() => {}
    }
}
