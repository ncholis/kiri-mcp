//! The MCP tool definitions. The work is done in `sandbox` and `containers`.

use rmcp::{
    RoleServer, ServerHandler, handler::server::wrapper::Parameters, service::RequestContext, tool,
    tool_handler, tool_router,
};

use crate::{
    connection::connect,
    containers::{self, ListParams, LogsParams, ManageParams},
    sandbox::{self, SandboxParams},
};

pub struct KiriMcp {
    /// Labels this process's sandboxes, so that shutdown removes only its own.
    pub session: String,
}

/// Errors go back as tool errors, where the model can read and act on them.
fn reply(result: anyhow::Result<String>) -> Result<String, String> {
    result.map_err(|e| format!("{e:#}"))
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
        description = "Start, stop, restart or remove one container. Removing deletes it permanently.",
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
}

#[tool_handler(
    name = "kiri-mcp",
    instructions = "Runs commands in throwaway Kiri containers and manages existing ones. Use sandbox_exec for untrusted or experimental code."
)]
impl ServerHandler for KiriMcp {}
