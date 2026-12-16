//! `kiri share` keeps running for as long as the share is up, so the server
//! holds those processes.

use std::{collections::BTreeMap, process::Stdio, time::Duration};

use anyhow::{Context, Result, bail, ensure};
use rmcp::{
    schemars::{self, JsonSchema},
    serde_json::Value,
};
use serde::Deserialize;
use tokio::{
    io::{AsyncBufRead, AsyncBufReadExt, BufReader, Lines},
    process::Child,
    sync::Mutex,
};

use crate::cli::{kiri_command, required};

const START_TIMEOUT: Duration = Duration::from_secs(60);

/// `kiri share` would take these as its own commands.
const RESERVED: [&str; 8] = [
    "login", "logout", "status", "names", "reserve", "release", "help", "dev",
];

#[derive(Deserialize, JsonSchema)]
pub struct ShareParams {
    pub action: ShareAction,
    /// A local port or a container name. Needed for `start` and `stop`.
    pub target: Option<String>,
    /// For `start`: visitors must give this as the password.
    pub passcode: Option<String>,
}

#[derive(Deserialize, JsonSchema, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum ShareAction {
    /// Put the target on the public internet and return its address.
    Start,
    Stop,
    /// The shares this server has started.
    List,
}

/// Running shares by target.
#[derive(Default)]
pub struct Shares(Mutex<BTreeMap<String, (Child, String)>>);

impl Shares {
    pub async fn handle(
        &self,
        params: ShareParams,
        cancelled: impl Future<Output = ()>,
    ) -> Result<String> {
        let mut shares = self.0.lock().await;
        shares.retain(|_, (child, _)| matches!(child.try_wait(), Ok(None)));
        match params.action {
            ShareAction::Start => {
                let target = required(&params.target, "target")?;
                check_target(target)?;
                if let Some((_, url)) = shares.get(target) {
                    return Ok(format!("{target} is already shared at {url}"));
                }
                let (child, url) = tokio::select! {
                    started = start(target, params.passcode.as_deref()) => started?,
                    _ = cancelled => bail!("cancelled"),
                };
                let text = format!("{target} is public at {url} until it is stopped");
                shares.insert(target.to_owned(), (child, url));
                Ok(text)
            }
            ShareAction::Stop => {
                let target = required(&params.target, "target")?;
                let (mut child, _) = shares
                    .remove(target)
                    .with_context(|| format!("{target} is not shared by this server"))?;
                child.kill().await?;
                Ok(format!("{target} is no longer shared"))
            }
            ShareAction::List if shares.is_empty() => Ok("No shares.".into()),
            ShareAction::List => Ok(shares
                .iter()
                .map(|(target, (_, url))| format!("{target}\t{url}"))
                .collect::<Vec<_>>()
                .join("\n")),
        }
    }

    /// Called before the process exits, which runs no destructors.
    pub async fn stop_all(&self) {
        for (child, _) in self.0.lock().await.values_mut() {
            let _ = child.kill().await;
        }
    }
}

fn check_target(target: &str) -> Result<()> {
    ensure!(
        !target.is_empty() && !target.starts_with('-') && !RESERVED.contains(&target),
        "`{target}` is not a port or a container name"
    );
    Ok(())
}

async fn start(target: &str, passcode: Option<&str>) -> Result<(Child, String)> {
    let mut command = kiri_command()?;
    command.args(["share", target, "--json"]);
    if let Some(passcode) = passcode {
        command.args(["--auth", passcode]);
    }
    let mut child = command
        .stdout(Stdio::piped())
        .spawn()
        .context("could not start `kiri share`")?;
    let stdout = child.stdout.take().context("no output from `kiri share`")?;
    let mut lines = BufReader::new(stdout).lines();
    let url = tokio::time::timeout(START_TIMEOUT, live_url(&mut lines))
        .await
        .context("the share did not come up in time")??;
    // It prints a line per visitor and would block on a full pipe.
    tokio::spawn(async move { while let Ok(Some(_)) = lines.next_line().await {} });
    Ok((child, url))
}

/// Reads events until the share is live or has ended.
async fn live_url(lines: &mut Lines<impl AsyncBufRead + Unpin>) -> Result<String> {
    while let Some(line) = lines.next_line().await? {
        let event: Value = rmcp::serde_json::from_str(&line).unwrap_or_default();
        match event["event"].as_str() {
            Some("live") => {
                return Ok(event["url"]
                    .as_str()
                    .context("the share has no address")?
                    .to_owned());
            }
            Some("ended") => bail!(
                "sharing failed: {}",
                event["reason"].as_str().unwrap_or("no reason given")
            ),
            _ => {}
        }
    }
    bail!(
        "`kiri share` stopped before the share was up; run `kiri share status` to check the sign-in"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn read(events: &str) -> Result<String> {
        live_url(&mut BufReader::new(events.as_bytes()).lines()).await
    }

    #[tokio::test]
    async fn waits_for_the_address() {
        let url = read(
            "{\"event\":\"connecting\",\"server\":\"s\"}\nnot json\n{\"event\":\"live\",\"url\":\"https://x.runkiri.cloud\"}\n",
        );
        assert_eq!(url.await.unwrap(), "https://x.runkiri.cloud");

        let error = read("{\"event\":\"ended\",\"reason\":\"not signed in\",\"error\":true}\n");
        assert!(
            error
                .await
                .unwrap_err()
                .to_string()
                .contains("not signed in")
        );
        assert!(read("").await.is_err());
    }

    #[test]
    fn account_commands_are_not_targets() {
        assert!(check_target("logout").is_err());
        assert!(check_target("--help").is_err());
        assert!(check_target("3000").is_ok());
    }
}
