//! Finds and connects to the Kiri daemon's Docker-compatible API.

use std::{path::PathBuf, time::Duration};

use anyhow::{Context, Result, bail};
use bollard::Docker;

const PING_TIMEOUT: Duration = Duration::from_secs(5);

/// Connects to the first endpoint that answers a ping.
///
/// Called for every tool call, so the server starts without a daemon and
/// recovers on its own once the daemon is (re)started.
pub async fn connect() -> Result<Docker> {
    let hosts = candidates(std::env::home_dir(), std::env::var("DOCKER_HOST").ok());
    let mut failures = String::new();
    for host in hosts {
        match try_host(&host).await {
            Ok(docker) => return Ok(docker),
            Err(e) => failures.push_str(&format!("\n- {host}: {e:#}")),
        }
    }
    bail!(
        "Cannot reach the Kiri daemon; it is probably not running. \
         Open the Kiri app or run `kiri start`, then retry.\nTried:{failures}"
    )
}

async fn try_host(host: &str) -> Result<Docker> {
    let docker = Docker::connect_with_host(host)?;
    tokio::time::timeout(PING_TIMEOUT, docker.ping())
        .await
        .context("no reply to ping")??;
    Ok(docker)
}

/// Endpoints in the order they are tried: Kiri's own, then `DOCKER_HOST`, or
/// the platform's default Docker endpoint when `DOCKER_HOST` is not set.
fn candidates(home: Option<PathBuf>, docker_host: Option<String>) -> Vec<String> {
    let mut hosts = Vec::new();
    if cfg!(windows) {
        // On Windows Kiri runs in WSL 2 and serves the API on a named pipe.
        hosts.push("npipe:////./pipe/kiri".to_owned());
    } else {
        if let Some(home) = home {
            hosts.push(format!("unix://{}/.kiri/run/docker.sock", home.display()));
        }
        // Where the daemon listens when it runs as root (the Linux service).
        hosts.push("unix:///run/kiri/docker.sock".to_owned());
    }
    let default = if cfg!(windows) {
        "npipe:////./pipe/docker_engine"
    } else {
        "unix:///var/run/docker.sock"
    };
    hosts.push(
        docker_host
            .filter(|h| !h.is_empty())
            .unwrap_or_else(|| default.to_owned()),
    );
    hosts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kiri_comes_first_and_docker_host_replaces_the_default() {
        let home = Some(PathBuf::from("/home/me"));
        let hosts = candidates(home.clone(), None);
        if cfg!(windows) {
            assert_eq!(
                hosts,
                ["npipe:////./pipe/kiri", "npipe:////./pipe/docker_engine"]
            );
        } else {
            assert_eq!(
                hosts,
                [
                    "unix:///home/me/.kiri/run/docker.sock",
                    "unix:///run/kiri/docker.sock",
                    "unix:///var/run/docker.sock"
                ]
            );
        }

        let hosts = candidates(home, Some("tcp://127.0.0.1:2375".into()));
        assert!(hosts[0].contains("kiri"));
        assert_eq!(hosts.last().unwrap(), "tcp://127.0.0.1:2375");
        assert!(!hosts.iter().any(|h| h.contains("/var/run/docker.sock")));
    }

    #[tokio::test]
    async fn unreachable_endpoint_is_an_error() {
        // Port 1 on loopback: nothing listens there.
        assert!(try_host("tcp://127.0.0.1:1").await.is_err());
    }
}
