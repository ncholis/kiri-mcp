//! The MCP tool definitions. The work is done in the other modules.

use std::{sync::Arc, time::Duration};

use rmcp::{
    RoleServer, ServerHandler, handler::server::wrapper::Parameters, service::RequestContext, tool,
    tool_handler, tool_router,
};

use crate::{
    cli::{self, Args},
    commands::*,
    connection::connect,
    containers::{self, ListParams, LogsParams, ManageParams},
    sandbox::{self, SandboxParams},
    share::{ShareParams, Shares},
};

const QUICK: Duration = Duration::from_secs(60);
/// For what may download or build.
const SLOW: Duration = Duration::from_secs(1800);

pub struct KiriMcp {
    /// Labels this process's sandboxes, so that shutdown removes only its own.
    pub session: String,
    pub shares: Arc<Shares>,
}

/// Errors go back as tool errors, where the model can read and act on them.
fn reply(result: anyhow::Result<String>) -> Result<String, String> {
    result.map_err(|e| format!("{e:#}"))
}

async fn kiri(
    args: anyhow::Result<Args>,
    timeout: Duration,
    context: RequestContext<RoleServer>,
) -> Result<String, String> {
    reply(async { cli::kiri(args?, None, timeout, context.ct.cancelled()).await }.await)
}

#[tool_router]
impl KiriMcp {
    #[tool(
        description = "Run a shell command in a fresh, throwaway Kiri container and return its exit code, stdout and stderr (4000 characters at most, the middle is cut). The container is always deleted afterwards, so no files persist between calls. No network unless `network` is true. A missing image is pulled first.",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            open_world_hint = true
        )
    )]
    async fn sandbox_exec(
        &self,
        Parameters(params): Parameters<SandboxParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<String, String> {
        reply(
            async {
                let docker = connect().await?;
                sandbox::exec(&docker, params, &self.session, context.ct.cancelled()).await
            }
            .await,
        )
    }

    #[tool(
        description = "List containers with their ID, name, image, status and ports.",
        annotations(read_only_hint = true)
    )]
    async fn list_containers(
        &self,
        Parameters(params): Parameters<ListParams>,
    ) -> Result<String, String> {
        reply(async { containers::list(&connect().await?, params).await }.await)
    }

    #[tool(
        description = "Start, stop, restart, kill, pause, unpause or remove one container. Removing deletes it permanently.",
        annotations(read_only_hint = false, destructive_hint = true)
    )]
    async fn manage_container(
        &self,
        Parameters(params): Parameters<ManageParams>,
    ) -> Result<String, String> {
        reply(async { containers::manage(&connect().await?, params).await }.await)
    }

    #[tool(
        description = "Return the last lines of a container's logs (4000 characters at most, the middle is cut).",
        annotations(read_only_hint = true)
    )]
    async fn container_logs(
        &self,
        Parameters(params): Parameters<LogsParams>,
    ) -> Result<String, String> {
        reply(async { containers::logs(&connect().await?, params).await }.await)
    }

    #[tool(
        description = "Show the state of Kiri itself: engine, version, disk usage, `doctor` checks, recent engine logs, updates, USB devices and current settings.",
        annotations(read_only_hint = true)
    )]
    async fn kiri_status(
        &self,
        Parameters(params): Parameters<StatusParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<String, String> {
        kiri(Ok(params.args()), QUICK, context).await
    }

    #[tool(
        description = "List images, networks, volumes, Linux machines or Compose projects. For containers use list_containers.",
        annotations(read_only_hint = true)
    )]
    async fn list_resources(
        &self,
        Parameters(params): Parameters<ListResourcesParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<String, String> {
        kiri(Ok(params.args()), QUICK, context).await
    }

    #[tool(
        description = "Look at one container, image, network or volume: its configuration, or a container's resource use, processes, changed files or ports.",
        annotations(read_only_hint = true)
    )]
    async fn inspect(
        &self,
        Parameters(params): Parameters<InspectParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<String, String> {
        kiri(params.args(), QUICK, context).await
    }

    #[tool(
        description = "Search Docker Hub for images.",
        annotations(read_only_hint = true, open_world_hint = true)
    )]
    async fn search_images(
        &self,
        Parameters(params): Parameters<SearchParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<String, String> {
        kiri(params.args(), QUICK, context).await
    }

    #[tool(
        description = "Find known vulnerabilities in an image. The first scan downloads a database of about 230 MB.",
        annotations(read_only_hint = true, open_world_hint = true)
    )]
    async fn scan_image(
        &self,
        Parameters(params): Parameters<ScanParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<String, String> {
        kiri(params.args(), SLOW, context).await
    }

    #[tool(
        description = "Start a long-running container in the background, such as a web server or database. For a one-off command use sandbox_exec.",
        annotations(destructive_hint = false, open_world_hint = true)
    )]
    async fn run_container(
        &self,
        Parameters(params): Parameters<RunParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<String, String> {
        kiri(params.args(), SLOW, context).await
    }

    #[tool(
        description = "Copy files or folders between this computer and a container.",
        annotations(destructive_hint = true)
    )]
    async fn copy_files(
        &self,
        Parameters(params): Parameters<CopyParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<String, String> {
        kiri(params.args(), SLOW, context).await
    }

    #[tool(
        description = "Rename a container, or change its memory, CPU or restart settings.",
        annotations(destructive_hint = false)
    )]
    async fn modify_container(
        &self,
        Parameters(params): Parameters<ModifyParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<String, String> {
        kiri(params.args(), QUICK, context).await
    }

    #[tool(
        description = "Pull, push, tag or remove an image, commit a container to an image, or save and load images as tar files.",
        annotations(destructive_hint = true, open_world_hint = true)
    )]
    async fn manage_image(
        &self,
        Parameters(params): Parameters<ImageParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<String, String> {
        kiri(params.args(), SLOW, context).await
    }

    #[tool(
        description = "Build an image from a Dockerfile.",
        annotations(destructive_hint = false, open_world_hint = true)
    )]
    async fn build_image(
        &self,
        Parameters(params): Parameters<BuildParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<String, String> {
        kiri(params.args(), SLOW, context).await
    }

    #[tool(
        description = "Create or remove a network, or connect and disconnect a container.",
        annotations(destructive_hint = true)
    )]
    async fn manage_network(
        &self,
        Parameters(params): Parameters<NetworkParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<String, String> {
        kiri(params.args(), QUICK, context).await
    }

    #[tool(
        description = "Create or remove a volume. Removing deletes its data permanently.",
        annotations(destructive_hint = true)
    )]
    async fn manage_volume(
        &self,
        Parameters(params): Parameters<VolumeParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<String, String> {
        kiri(params.args(), QUICK, context).await
    }

    #[tool(
        description = "Permanently delete everything unused of one kind: stopped containers, images, networks, volumes or build cache.",
        annotations(destructive_hint = true)
    )]
    async fn prune(
        &self,
        Parameters(params): Parameters<PruneParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<String, String> {
        kiri(Ok(params.args()), SLOW, context).await
    }

    #[tool(
        description = "Control Kiri's single-node Kubernetes cluster. Once started, it is the `kiri` context of kubectl.",
        annotations(destructive_hint = true)
    )]
    async fn kubernetes(
        &self,
        Parameters(params): Parameters<KubernetesParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<String, String> {
        kiri(Ok(params.args()), SLOW, context).await
    }

    #[tool(
        description = "Create and control Linux machines, which keep their files and see this computer's home folder. `exec` runs a command in one.",
        annotations(destructive_hint = true, open_world_hint = true)
    )]
    async fn machine(
        &self,
        Parameters(params): Parameters<MachineParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<String, String> {
        kiri(params.args(), SLOW, context).await
    }

    #[tool(
        description = "Start, stop or restart the Kiri engine, or reclaim its unused disk space.",
        annotations(destructive_hint = true)
    )]
    async fn engine(
        &self,
        Parameters(params): Parameters<EngineParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<String, String> {
        kiri(Ok(params.args()), SLOW, context).await
    }

    #[tool(
        description = "Attach a USB device to Kiri for use in containers, or detach it (beta).",
        annotations(destructive_hint = false)
    )]
    async fn usb(
        &self,
        Parameters(params): Parameters<UsbParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<String, String> {
        kiri(params.args(), QUICK, context).await
    }

    #[tool(
        description = "Change a Kiri setting. See the current one with kiri_status.",
        annotations(destructive_hint = true)
    )]
    async fn configure(
        &self,
        Parameters(params): Parameters<ConfigureParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<String, String> {
        kiri(params.args(), QUICK, context).await
    }

    #[tool(
        description = "Bring images, volumes and containers over from OrbStack or Docker Desktop. Only lists them unless `dry_run` is false. Not on Linux.",
        annotations(destructive_hint = false)
    )]
    async fn import_resources(
        &self,
        Parameters(params): Parameters<ImportParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<String, String> {
        kiri(params.args(), SLOW, context).await
    }

    #[tool(
        description = "Run a shell command in a container that is already running.",
        annotations(destructive_hint = true, open_world_hint = true)
    )]
    async fn exec_in_container(
        &self,
        Parameters(params): Parameters<ExecParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<String, String> {
        let timeout = Duration::from_secs(params.timeout_secs.into());
        kiri(params.args(), timeout, context).await
    }

    #[tool(
        description = "Run Docker Compose on a project: up, down, ps, logs, start, stop, restart, build or pull.",
        annotations(destructive_hint = true, open_world_hint = true)
    )]
    async fn compose(
        &self,
        Parameters(params): Parameters<ComposeParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<String, String> {
        reply(
            async {
                let dir = Some(params.project_dir.as_path());
                cli::kiri(params.args()?, dir, SLOW, context.ct.cancelled()).await
            }
            .await,
        )
    }

    #[tool(
        description = "Put a local port or a container on the public internet with Kiri Share, stop that, or list the active shares. Anyone with the address can reach it unless `passcode` is set. Shares end when this server exits.",
        annotations(destructive_hint = true, open_world_hint = true)
    )]
    async fn share(
        &self,
        Parameters(params): Parameters<ShareParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<String, String> {
        reply(self.shares.handle(params, context.ct.cancelled()).await)
    }
}

#[tool_handler(
    name = "kiri-mcp",
    instructions = "Operates the Kiri container runtime. Use sandbox_exec for one-off or untrusted commands, run_container for services, and kiri_status when something does not work."
)]
impl ServerHandler for KiriMcp {}
