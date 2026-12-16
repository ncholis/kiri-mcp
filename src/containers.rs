//! Tools for containers that already exist: list, manage, logs.

use anyhow::Result;
use bollard::{
    Docker,
    container::{StartContainerResult, StopContainerResult},
    models::PortSummary,
    query_parameters::{ListContainersOptions, LogsOptions},
};
use futures_util::TryStreamExt;
use rmcp::schemars::{self, JsonSchema};
use serde::Deserialize;

use crate::output::{Capture, MAX_CHARS};

#[derive(Deserialize, JsonSchema)]
pub struct ListParams {
    /// Include stopped containers.
    #[serde(default = "default_all")]
    pub all: bool,
}

fn default_all() -> bool {
    true
}

#[derive(Deserialize, JsonSchema)]
pub struct ManageParams {
    /// Container name or ID.
    pub container: String,
    pub action: Action,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Start,
    Stop,
    Restart,
    /// Stop at once, without letting the process clean up.
    Kill,
    Pause,
    Unpause,
    /// Delete the container. It must be stopped first.
    Remove,
}

#[derive(Deserialize, JsonSchema)]
pub struct LogsParams {
    /// Container name or ID.
    pub container: String,
    /// How many of the last lines to return.
    #[serde(default = "default_lines")]
    pub lines: u32,
}

fn default_lines() -> u32 {
    100
}

pub async fn list(docker: &Docker, params: ListParams) -> Result<String> {
    let containers = docker
        .list_containers(Some(ListContainersOptions {
            all: params.all,
            ..Default::default()
        }))
        .await?;
    if containers.is_empty() {
        return Ok("No containers.".into());
    }
    let mut table = "ID\tNAME\tIMAGE\tSTATUS\tPORTS".to_owned();
    for c in containers {
        let id: String = c.id.unwrap_or_default().chars().take(12).collect();
        let names = c.names.unwrap_or_default();
        let names: Vec<_> = names.iter().map(|n| n.trim_start_matches('/')).collect();
        let ports: Vec<_> = c.ports.unwrap_or_default().iter().map(port).collect();
        table.push_str(&format!(
            "\n{id}\t{}\t{}\t{}\t{}",
            names.join(","),
            c.image.unwrap_or_default(),
            c.status.unwrap_or_default(),
            ports.join(", "),
        ));
    }
    Ok(table)
}

/// `0.0.0.0:8080->80/tcp` when published, `80/tcp` when only exposed.
fn port(p: &PortSummary) -> String {
    let proto = p.typ.map(|t| t.to_string()).unwrap_or_default();
    match p.public_port {
        Some(public) => format!(
            "{}:{public}->{}/{proto}",
            p.ip.as_deref().unwrap_or_default(),
            p.private_port
        ),
        None => format!("{}/{proto}", p.private_port),
    }
}

pub async fn manage(docker: &Docker, params: ManageParams) -> Result<String> {
    let name = &params.container;
    let done = match params.action {
        Action::Start => match docker.start_container(name, None).await? {
            StartContainerResult::AlreadyStarted => "was already running",
            _ => "started",
        },
        Action::Stop => match docker.stop_container(name, None).await? {
            StopContainerResult::AlreadyStopped => "was already stopped",
            _ => "stopped",
        },
        Action::Restart => {
            docker.restart_container(name, None).await?;
            "restarted"
        }
        Action::Kill => {
            docker.kill_container(name, None).await?;
            "killed"
        }
        Action::Pause => {
            docker.pause_container(name).await?;
            "paused"
        }
        Action::Unpause => {
            docker.unpause_container(name).await?;
            "unpaused"
        }
        Action::Remove => {
            docker.remove_container(name, None).await?;
            "removed"
        }
    };
    Ok(format!("{name} {done}"))
}

pub async fn logs(docker: &Docker, params: LogsParams) -> Result<String> {
    let mut captured = Capture::default();
    let mut stream = docker.logs(
        &params.container,
        Some(LogsOptions {
            stdout: true,
            stderr: true,
            tail: params.lines.to_string(),
            ..Default::default()
        }),
    );
    while let Some(line) = stream.try_next().await? {
        captured.push(&line.into_bytes());
    }
    let text = captured.render(MAX_CHARS);
    Ok(if text.is_empty() {
        "(no logs)".into()
    } else {
        text
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use bollard::models::PortSummaryTypeEnum;

    #[test]
    fn ports_show_published_and_exposed() {
        let mut p = PortSummary {
            ip: Some("0.0.0.0".into()),
            private_port: 80,
            public_port: Some(8080),
            typ: Some(PortSummaryTypeEnum::TCP),
        };
        assert_eq!(port(&p), "0.0.0.0:8080->80/tcp");
        p.public_port = None;
        assert_eq!(port(&p), "80/tcp");
    }
}
