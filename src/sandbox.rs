//! `sandbox_exec`: one command in one throwaway container.

use std::{collections::HashMap, time::Duration};

use anyhow::{Context, Result, anyhow, bail, ensure};
use bollard::{
    Docker,
    container::LogOutput,
    errors::Error as DockerError,
    models::{ContainerCreateBody, HostConfig, HostConfigLogConfig},
    query_parameters::{
        AttachContainerOptions, CreateImageOptions, ListContainersOptions, RemoveContainerOptions,
    },
};
use futures_util::{StreamExt, TryStreamExt};
use rmcp::schemars::{self, JsonSchema};
use serde::Deserialize;

use crate::{
    connection::connect,
    output::{Capture, MAX_CHARS, render_pair},
};

const SESSION_LABEL: &str = "kiri-mcp.session";
const PULL_TIMEOUT: Duration = Duration::from_secs(300);
const PIDS_LIMIT: i64 = 256;

// 6 MB is the smallest limit the Docker API accepts; 0 would mean unlimited.
const MEMORY_MB: std::ops::RangeInclusive<u32> = 6..=8192;
const TIMEOUT_SECS: std::ops::RangeInclusive<u32> = 1..=600;

/// Part of `MAX_CHARS` set aside for the status line and the headings.
const STATUS_CHARS: usize = 150;

#[derive(Deserialize, JsonSchema)]
pub struct SandboxParams {
    /// Shell command, run with `/bin/sh -c`.
    pub command: String,
    /// Image to run it in. It must contain `/bin/sh`.
    #[serde(default = "default_image")]
    pub image: String,
    /// Allow network access.
    #[serde(default)]
    pub network: bool,
    /// Memory limit in MB, 6 to 8192.
    #[serde(default = "default_memory_mb")]
    pub memory_mb: u32,
    /// The command is killed after this many seconds, 1 to 600. Pulling a
    /// missing image does not count.
    #[serde(default = "default_timeout_secs")]
    pub timeout_secs: u32,
}

fn default_image() -> String {
    "alpine:latest".into()
}

fn default_memory_mb() -> u32 {
    256
}

fn default_timeout_secs() -> u32 {
    30
}

/// Runs the command and always removes the container, also when the command
/// fails, times out or `cancelled` resolves.
pub async fn exec(
    docker: &Docker,
    params: SandboxParams,
    session: &str,
    cancelled: impl Future<Output = ()>,
) -> Result<String> {
    ensure!(
        MEMORY_MB.contains(&params.memory_mb),
        "memory_mb must be between {} and {}",
        MEMORY_MB.start(),
        MEMORY_MB.end()
    );
    ensure!(
        TIMEOUT_SECS.contains(&params.timeout_secs),
        "timeout_secs must be between {} and {}",
        TIMEOUT_SECS.start(),
        TIMEOUT_SECS.end()
    );
    tokio::pin!(cancelled);

    let config = container_config(&params, session);
    let created = match docker.create_container(None, config.clone()).await {
        Err(DockerError::DockerResponseServerError {
            status_code: 404, ..
        }) => {
            tokio::select! {
                pulled = pull(docker, &params.image) => pulled?,
                _ = &mut cancelled => bail!("cancelled"),
            }
            docker.create_container(None, config).await
        }
        other => other,
    };
    let id = created.context("could not create the sandbox")?.id;

    let result = tokio::select! {
        result = run(docker, &id, &params) => result,
        _ = &mut cancelled => Err(anyhow!("cancelled")),
    };
    match (result, remove(docker, &id).await) {
        (result, Ok(())) => result,
        (Ok(text), Err(e)) => Ok(format!(
            "{text}\n[warning: sandbox container {id} was not removed: {e}]"
        )),
        (Err(run), Err(e)) => {
            Err(run.context(format!("sandbox container {id} was not removed ({e})")))
        }
    }
}

fn container_config(params: &SandboxParams, session: &str) -> ContainerCreateBody {
    let memory = i64::from(params.memory_mb) * 1024 * 1024;
    ContainerCreateBody {
        image: Some(params.image.clone()),
        // Replaces the image's own entrypoint, which could swallow the command.
        entrypoint: Some(vec!["/bin/sh".into(), "-c".into()]),
        cmd: Some(vec![params.command.clone()]),
        labels: Some(HashMap::from([(SESSION_LABEL.into(), session.into())])),
        host_config: Some(HostConfig {
            network_mode: Some(if params.network { "bridge" } else { "none" }.into()),
            memory: Some(memory),
            // Equal to `memory`, or the command could use swap beyond the limit.
            memory_swap: Some(memory),
            pids_limit: Some(PIDS_LIMIT),
            security_opt: Some(vec!["no-new-privileges".into()]),
            // Output is read from the attached stream; a log file would let a
            // noisy command fill the disk.
            log_config: Some(HostConfigLogConfig {
                typ: Some("none".into()),
                config: None,
            }),
            ..Default::default()
        }),
        ..Default::default()
    }
}

async fn pull(docker: &Docker, image: &str) -> Result<()> {
    let options = CreateImageOptions {
        from_image: Some(with_tag(image)),
        ..Default::default()
    };
    let progress = docker.create_image(Some(options), None, None);
    tokio::time::timeout(PULL_TIMEOUT, progress.try_for_each(|_| async { Ok(()) }))
        .await
        .with_context(|| format!("pulling {image} took over {} s", PULL_TIMEOUT.as_secs()))?
        .with_context(|| format!("could not pull {image}"))
}

/// Without a tag the Docker API pulls every tag of the repository.
fn with_tag(image: &str) -> String {
    let name = image.rsplit('/').next().unwrap_or(image);
    if name.contains([':', '@']) {
        image.to_owned()
    } else {
        format!("{image}:latest")
    }
}

async fn run(docker: &Docker, id: &str, params: &SandboxParams) -> Result<String> {
    // Attach before starting, so that no output is missed.
    let mut attached = docker
        .attach_container(
            id,
            Some(AttachContainerOptions {
                stream: true,
                stdout: true,
                stderr: true,
                ..Default::default()
            }),
        )
        .await?;
    docker
        .start_container(id, None)
        .await
        .context("could not start the sandbox")?;

    let mut stdout = Capture::default();
    let mut stderr = Capture::default();
    let finished = tokio::time::timeout(Duration::from_secs(params.timeout_secs.into()), async {
        while let Some(chunk) = attached.output.try_next().await? {
            match chunk {
                LogOutput::StdErr { message } => stderr.push(&message),
                other => stdout.push(&other.into_bytes()),
            }
        }
        exit_status(docker, id, params.memory_mb).await
    })
    .await;

    let status = match finished {
        Ok(status) => status?,
        Err(_) => format!("timed out after {} s, killed", params.timeout_secs),
    };
    let (stdout, stderr) = render_pair(&stdout, &stderr, MAX_CHARS - STATUS_CHARS);
    let mut text = status;
    for (name, output) in [("stdout", stdout), ("stderr", stderr)] {
        if !output.is_empty() {
            text.push_str(&format!("\n--- {name} ---\n{output}"));
        }
    }
    Ok(text)
}

async fn exit_status(docker: &Docker, id: &str, memory_mb: u32) -> Result<String> {
    let code = match docker.wait_container(id, None).next().await {
        Some(Ok(done)) => done.status_code,
        // Bollard reports a nonzero exit code as an error.
        Some(Err(DockerError::DockerContainerWaitError { code, .. })) => code,
        Some(Err(e)) => return Err(e.into()),
        None => bail!("the daemon did not report an exit code"),
    };
    let state = docker.inspect_container(id, None).await?.state;
    let oom = state.and_then(|s| s.oom_killed).unwrap_or(false);
    Ok(if oom {
        format!("exit code: {code} (hit the {memory_mb} MB memory limit)")
    } else {
        format!("exit code: {code}")
    })
}

async fn remove(docker: &Docker, id: &str) -> Result<(), DockerError> {
    let options = RemoveContainerOptions {
        force: true,
        v: true,
        ..Default::default()
    };
    docker.remove_container(id, Some(options)).await
}

/// Removes sandboxes that were still running when the server was told to stop.
pub async fn remove_leftovers(session: &str) {
    let Ok(docker) = connect().await else { return };
    let options = ListContainersOptions {
        all: true,
        filters: Some(HashMap::from([(
            "label".to_owned(),
            vec![format!("{SESSION_LABEL}={session}")],
        )])),
        ..Default::default()
    };
    for container in docker
        .list_containers(Some(options))
        .await
        .unwrap_or_default()
    {
        if let Some(id) = container.id {
            // Fails harmlessly if the cancelled tool call removed it already.
            let _ = remove(&docker, &id).await;
        }
    }
}

#[cfg(test)]
mod tests;
