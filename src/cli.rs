//! Runs the `kiri` command line, which covers everything the Docker API does not.

use std::{
    env,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

use anyhow::{Context, Result, bail, ensure};
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    process::Command,
};

use crate::output::{Capture, report};

/// How long to keep reading after `kiri` exits: a background process it
/// started may hold the pipes open for good.
const DRAIN: Duration = Duration::from_secs(1);

/// Arguments for one `kiri` call. They never pass through a shell.
#[derive(Debug, PartialEq)]
pub struct Args(Vec<String>);

impl Args {
    pub fn new(words: &[&str]) -> Self {
        Self(words.iter().map(|w| (*w).to_owned()).collect())
    }

    /// `--flag value`, when there is a value.
    pub fn flag(mut self, flag: &str, value: Option<impl ToString>) -> Self {
        if let Some(value) = value {
            self.0.extend([flag.to_owned(), value.to_string()]);
        }
        self
    }

    /// `--flag value` for each value.
    pub fn flags(self, flag: &str, values: impl IntoIterator<Item = impl ToString>) -> Self {
        values
            .into_iter()
            .fold(self, |args, value| args.flag(flag, Some(value)))
    }

    /// `--flag`, when `on`.
    pub fn switch(mut self, flag: &str, on: bool) -> Self {
        if on {
            self.0.push(flag.to_owned());
        }
        self
    }

    /// A positional value. It must not be read as a flag, which could turn a
    /// harmless command into another one.
    pub fn value(mut self, name: &str, value: &str) -> Result<Self> {
        ensure!(!value.is_empty(), "{name} must not be empty");
        ensure!(!value.starts_with('-'), "{name} must not start with '-'");
        self.0.push(value.to_owned());
        Ok(self)
    }

    /// Words passed on as they are, such as the command of a container.
    pub fn rest(mut self, words: impl IntoIterator<Item = String>) -> Self {
        self.0.extend(words);
        self
    }
}

/// The value of a parameter that only some actions need.
pub fn required<'a>(value: &'a Option<String>, name: &str) -> Result<&'a str> {
    value
        .as_deref()
        .with_context(|| format!("this action needs `{name}`"))
}

/// Runs `kiri` and returns its output. A failure is an error with the output.
pub async fn kiri(
    args: Args,
    dir: Option<&Path>,
    timeout: Duration,
    cancelled: impl Future<Output = ()>,
) -> Result<String> {
    let mut command = kiri_command()?;
    command.args(args.0);
    if let Some(dir) = dir {
        ensure!(dir.is_dir(), "{} is not a folder", dir.display());
        command.current_dir(dir);
    }
    tokio::select! {
        result = run(command, timeout) => result,
        _ = cancelled => bail!("cancelled"),
    }
}

/// A `kiri` command that cannot read this server's stdin, the MCP channel,
/// and dies when dropped.
pub fn kiri_command() -> Result<Command> {
    let binary = find_kiri().context(
        "Cannot find the `kiri` command. Install Kiri from https://runkiri.com, \
         or set KIRI_BIN to its full path in this MCP server's environment.",
    )?;
    let mut command = Command::new(binary);
    command
        .env("NO_COLOR", "1")
        .stdin(Stdio::null())
        .kill_on_drop(true);
    Ok(command)
}

fn find_kiri() -> Option<PathBuf> {
    if let Some(binary) = env::var_os("KIRI_BIN") {
        return Some(binary.into());
    }
    let mut dirs: Vec<PathBuf> =
        env::split_paths(&env::var_os("PATH").unwrap_or_default()).collect();
    // Desktop apps start MCP servers with a short PATH that misses these.
    if cfg!(windows) {
        dirs.extend(env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Kiri").join("bin")));
    } else {
        dirs.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
        dirs.extend(env::home_dir().map(|d| d.join(".local/bin")));
    }
    let name = format!("kiri{}", env::consts::EXE_SUFFIX);
    dirs.into_iter()
        .map(|d| d.join(&name))
        .find(|p| p.is_file())
}

async fn run(mut command: Command, timeout: Duration) -> Result<String> {
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("could not start `kiri`")?;
    let (mut stdout, mut stderr) = (Capture::default(), Capture::default());
    let finished = {
        let pumps = futures_util::future::join(
            pump(child.stdout.take(), &mut stdout),
            pump(child.stderr.take(), &mut stderr),
        );
        tokio::pin!(pumps);
        tokio::time::timeout(timeout, async {
            tokio::select! {
                status = child.wait() => {
                    let _ = tokio::time::timeout(DRAIN, &mut pumps).await;
                    status
                }
                _ = &mut pumps => child.wait().await,
            }
        })
        .await
    };
    let Ok(status) = finished else {
        let status = format!("timed out after {} s, stopped waiting", timeout.as_secs());
        bail!(report(&status, &stdout, &stderr));
    };
    let status = status?;
    let code = status.code().map_or("none".into(), |c| c.to_string());
    let text = report(&format!("exit code: {code}"), &stdout, &stderr);
    ensure!(status.success(), text);
    Ok(text)
}

async fn pump(pipe: Option<impl AsyncRead + Unpin>, into: &mut Capture) {
    let Some(mut pipe) = pipe else { return };
    let mut buffer = [0; 8192];
    while let Ok(n @ 1..) = pipe.read(&mut buffer).await {
        into.push(&buffer[..n]);
    }
}

#[cfg(test)]
impl Args {
    pub fn line(&self) -> String {
        self.0.join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positional_values_cannot_become_flags() {
        assert!(Args::new(&["rm"]).value("container", "--force").is_err());
        assert!(Args::new(&["rm"]).value("container", "").is_err());
        assert!(Args::new(&["rm"]).value("container", "web").is_ok());
    }

    #[tokio::test]
    async fn returns_output_and_fails_on_a_nonzero_exit() {
        let cargo = env!("CARGO");
        let mut ok = Command::new(cargo);
        ok.arg("--version");
        let text = run(ok, Duration::from_secs(60)).await.unwrap();
        assert!(
            text.starts_with("exit code: 0\n--- stdout ---\ncargo "),
            "{text}"
        );

        let mut bad = Command::new(cargo);
        bad.arg("no-such-subcommand");
        let error = run(bad, Duration::from_secs(60)).await.unwrap_err();
        assert!(error.to_string().contains("--- stderr ---"), "{error}");
    }

    #[tokio::test]
    async fn gives_up_after_the_timeout() {
        let mut slow = if cfg!(windows) {
            let mut c = Command::new("ping");
            c.args(["-n", "30", "127.0.0.1"]);
            c
        } else {
            let mut c = Command::new("sleep");
            c.arg("30");
            c
        };
        slow.kill_on_drop(true);
        let error = run(slow, Duration::from_secs(1)).await.unwrap_err();
        assert!(error.to_string().starts_with("timed out after 1 s"));
    }
}
