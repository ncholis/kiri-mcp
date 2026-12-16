//! MCP server that gives AI coding agents access to the Kiri container runtime.

mod connection;
mod containers;
mod output;
mod sandbox;
mod server;

use std::time::{SystemTime, UNIX_EPOCH};

use rmcp::{ServiceExt, transport::stdio};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let started = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let session = format!("{}-{started}", std::process::id());

    let service = server::KiriMcp {
        session: session.clone(),
    }
    .serve(stdio())
    .await?;

    tokio::select! {
        quit = service.waiting() => { quit?; }
        _ = shutdown_signal() => {}
    }
    sandbox::remove_leftovers(&session).await;

    // Tokio's stdin reader blocks a thread that would keep the runtime alive.
    std::process::exit(0)
}

async fn shutdown_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let mut term = signal(SignalKind::terminate()).expect("install SIGTERM handler");
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = term.recv() => {}
        }
    }
    #[cfg(not(unix))]
    let _ = tokio::signal::ctrl_c().await;
}
