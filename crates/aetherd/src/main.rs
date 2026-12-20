//! `aetherd` — Async Zero-Idle daemon binary for Aether Engine v2.1.

use std::process::ExitCode;

use aetherd::server::{DaemonConfig, run_server};
use aetherd::systemd::{init_telemetry, notify_ready, spawn_watchdog_if_enabled};
use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::watch;
use tracing::error;

#[tokio::main(flavor = "multi_thread", worker_threads = 2)]
async fn main() -> ExitCode {
    init_telemetry();

    let config = match DaemonConfig::from_env() {
        Ok(cfg) => cfg,
        Err(err) => {
            error!(error = %err, "failed to resolve aetherd configuration");
            return ExitCode::FAILURE;
        }
    };

    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    spawn_signal_handler(shutdown_tx);
    spawn_watchdog_if_enabled(shutdown_rx.clone());
    notify_ready();

    if let Err(err) = run_server(config, shutdown_rx).await {
        error!(error = %err, "aetherd exited with error");
        return ExitCode::FAILURE;
    }

    ExitCode::SUCCESS
}

fn spawn_signal_handler(shutdown_tx: watch::Sender<bool>) {
    tokio::spawn(async move {
        let mut sigterm = signal(SignalKind::terminate()).ok();
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = async {
                if let Some(ref mut stream) = sigterm {
                    stream.recv().await;
                } else {
                    std::future::pending::<()>().await;
                }
            } => {}
        }
        let _ = shutdown_tx.send(true);
    });
}
