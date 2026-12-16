//! Parameters of the tools that call `kiri`, and the arguments they become.

use std::{collections::BTreeMap, path::PathBuf};

use anyhow::{Result, ensure};
use rmcp::schemars::{self, JsonSchema};
use serde::Deserialize;

use crate::cli::{Args, required};

// ---- Looking around (read-only) ----

#[derive(Deserialize, JsonSchema)]
pub struct StatusParams {
    pub what: Status,
}

#[derive(Deserialize, JsonSchema, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Engine,
    Version,
    Info,
    DiskUsage,
    Doctor,
    Logs,
    UpdateCheck,
    Storage,
    Domains,
    Proxy,
    Addresses,
    Registry,
    Builder,
    BuildWith,
    UsbDevices,
}

impl StatusParams {
    pub fn args(self) -> Args {
        Args::new(match self.what {
            Status::Engine => &["engine", "status"],
            Status::Version => &["version"],
            Status::Info => &["info"],
            Status::DiskUsage => &["system", "df"],
            Status::Doctor => &["doctor"],
            Status::Logs => &["diag", "logs", "-n", "100"],
            Status::UpdateCheck => &["update", "--check"],
            Status::Storage => &["storage", "status"],
            Status::Domains => &["domains"],
            Status::Proxy => &["proxy", "status"],
            Status::Addresses => &["addresses", "status"],
            Status::Registry => &["registry"],
            Status::Builder => &["builder", "status"],
            Status::BuildWith => &["build-with", "status"],
            Status::UsbDevices => &["usb", "list"],
        })
    }
}

#[derive(Deserialize, JsonSchema)]
pub struct ListResourcesParams {
    pub kind: ListKind,
}

#[derive(Deserialize, JsonSchema, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum ListKind {
    Images,
    Networks,
    Volumes,
    Machines,
    ComposeProjects,
}

impl ListResourcesParams {
    pub fn args(self) -> Args {
        Args::new(match self.kind {
            ListKind::Images => &["images"],
            ListKind::Networks => &["network", "ls"],
            ListKind::Volumes => &["volume", "ls"],
            ListKind::Machines => &["machine", "list"],
            ListKind::ComposeProjects => &["compose", "ls", "--all"],
        })
    }
}

#[derive(Deserialize, JsonSchema)]
pub struct InspectParams {
    pub view: View,
    /// Name or ID of the container, image, network or volume.
    pub name: String,
    /// Go template that picks fields, such as `{{json .State}}`. Only for the
    /// views `container`, `image`, `network` and `volume`. Their full JSON is
    /// long and gets cut, so prefer a template.
    pub format: Option<String>,
}

#[derive(Deserialize, JsonSchema, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum View {
    Container,
    Image,
    Network,
    Volume,
    ImageHistory,
    ContainerStats,
    ContainerProcesses,
    ContainerChanges,
    ContainerPorts,
}

impl InspectParams {
    pub fn args(self) -> Result<Args> {
        let inspect = |kind| Args::new(&["inspect", "--type", kind]).flag("--format", self.format);
        match self.view {
            View::Container => inspect("container"),
            View::Image => inspect("image"),
            View::Network => inspect("network"),
            View::Volume => inspect("volume"),
            View::ImageHistory => Args::new(&["history"]),
            View::ContainerStats => Args::new(&["stats", "--no-stream"]),
            View::ContainerProcesses => Args::new(&["top"]),
            View::ContainerChanges => Args::new(&["diff"]),
            View::ContainerPorts => Args::new(&["port"]),
        }
        .value("name", &self.name)
    }
}

#[derive(Deserialize, JsonSchema)]
pub struct SearchParams {
    /// Words to look for on Docker Hub.
    pub query: String,
}

impl SearchParams {
    pub fn args(self) -> Result<Args> {
        Args::new(&["search", "--limit", "10"]).value("query", &self.query)
    }
}

#[derive(Deserialize, JsonSchema)]
pub struct ScanParams {
    pub image: String,
}

impl ScanParams {
    pub fn args(self) -> Result<Args> {
        Args::new(&["scan"]).value("image", &self.image)
    }
}

// ---- Containers ----

#[derive(Deserialize, JsonSchema)]
pub struct RunParams {
    pub image: String,
    /// Command and arguments, instead of the image's own.
    #[serde(default)]
    pub command: Vec<String>,
    pub name: Option<String>,
    /// Published ports, such as `127.0.0.1:8080:80`. Without an address the
    /// port is open to the whole network.
    #[serde(default)]
    pub ports: Vec<String>,
    /// Environment variables.
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    /// Mounts, such as `data:/var/lib/data` or `/host/folder:/app:ro`.
    #[serde(default)]
    pub volumes: Vec<String>,
    pub network: Option<String>,
    pub memory_mb: Option<u32>,
    pub cpus: Option<f64>,
    /// `no`, `on-failure`, `always` or `unless-stopped`.
    pub restart: Option<String>,
}

impl RunParams {
    pub fn args(self) -> Result<Args> {
        Ok(Args::new(&["run", "-d"])
            .flag("--name", self.name)
            .flags("-p", self.ports)
            .flags("-e", pairs(self.env))
            .flags("-v", self.volumes)
            .flag("--network", self.network)
            .flag("--memory", self.memory_mb.map(megabytes))
            .flag("--cpus", self.cpus)
            .flag("--restart", self.restart)
            .value("image", &self.image)?
            .rest(self.command))
    }
}

#[derive(Deserialize, JsonSchema)]
pub struct ExecParams {
    /// Name or ID of a running container.
    pub container: String,
    /// Shell command, run with `/bin/sh -c`.
    pub command: String,
    pub user: Option<String>,
    /// Working folder inside the container.
    pub workdir: Option<String>,
    /// Stop waiting after this many seconds. The command itself may go on
    /// running in the container.
    #[serde(default = "default_exec_timeout")]
    pub timeout_secs: u32,
}

fn default_exec_timeout() -> u32 {
    60
}

impl ExecParams {
    pub fn args(self) -> Result<Args> {
        Ok(Args::new(&["exec"])
            .flag("-u", self.user)
            .flag("-w", self.workdir)
            .value("container", &self.container)?
            .rest(shell(self.command)))
    }
}

#[derive(Deserialize, JsonSchema)]
pub struct CopyParams {
    /// A path on this computer, or `container:/path`.
    pub source: String,
    /// A path on this computer, or `container:/path`. Existing files are
    /// overwritten.
    pub destination: String,
}

impl CopyParams {
    pub fn args(self) -> Result<Args> {
        Args::new(&["cp"])
            .value("source", &self.source)?
            .value("destination", &self.destination)
    }
}

#[derive(Deserialize, JsonSchema)]
pub struct ModifyParams {
    /// Container name or ID.
    pub container: String,
    /// Rename it. Not together with the other changes.
    pub new_name: Option<String>,
    pub memory_mb: Option<u32>,
    pub cpus: Option<f64>,
    /// `no`, `on-failure`, `always` or `unless-stopped`.
    pub restart: Option<String>,
}

impl ModifyParams {
    pub fn args(self) -> Result<Args> {
        let limits = self.memory_mb.is_some() || self.cpus.is_some() || self.restart.is_some();
        ensure!(
            limits != self.new_name.is_some(),
            "give either `new_name`, or at least one of `memory_mb`, `cpus` and `restart`"
        );
        if let Some(name) = self.new_name {
            return Args::new(&["rename"])
                .value("container", &self.container)?
                .value("new_name", &name);
        }
        let memory = self.memory_mb.map(megabytes);
        Args::new(&["update"])
            .flag("--memory", memory.clone())
            // Docker refuses a memory limit above the old swap limit.
            .flag("--memory-swap", memory)
            .flag("--cpus", self.cpus)
            .flag("--restart", self.restart)
            .value("container", &self.container)
    }
}

// ---- Images, networks, volumes ----

#[derive(Deserialize, JsonSchema)]
pub struct ImageParams {
    pub action: ImageAction,
    /// Image reference. Every action except `load` needs it.
    pub image: Option<String>,
    /// For `tag`: the new reference.
    pub target: Option<String>,
    /// For `commit`: the container to make `image` from.
    pub container: Option<String>,
    /// For `save` and `load`: path of the tar file on this computer.
    pub file: Option<String>,
}

#[derive(Deserialize, JsonSchema, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum ImageAction {
    Pull,
    /// Upload to the registry named in the reference.
    Push,
    Tag,
    Remove,
    Commit,
    Save,
    Load,
}

impl ImageParams {
    pub fn args(self) -> Result<Args> {
        let image = || required(&self.image, "image");
        match self.action {
            ImageAction::Pull => Args::new(&["pull"]).value("image", image()?),
            ImageAction::Push => Args::new(&["push"]).value("image", image()?),
            ImageAction::Remove => Args::new(&["rmi"]).value("image", image()?),
            ImageAction::Tag => Args::new(&["tag"])
                .value("image", image()?)?
                .value("target", required(&self.target, "target")?),
            ImageAction::Commit => Args::new(&["commit"])
                .value("container", required(&self.container, "container")?)?
                .value("image", image()?),
            ImageAction::Save => Args::new(&["save"])
                .flag("-o", Some(required(&self.file, "file")?))
                .value("image", image()?),
            ImageAction::Load => {
                Ok(Args::new(&["load"]).flag("-i", Some(required(&self.file, "file")?)))
            }
        }
    }
}

#[derive(Deserialize, JsonSchema)]
pub struct BuildParams {
    /// Absolute path of the folder to build from.
    pub context: String,
    /// Name for the image, such as `app:dev`.
    pub tag: String,
    /// Path of the Dockerfile, when it is not `Dockerfile` in `context`.
    pub dockerfile: Option<String>,
    /// Stage to stop at.
    pub target: Option<String>,
    /// One platform, such as `linux/amd64`.
    pub platform: Option<String>,
    #[serde(default)]
    pub build_args: BTreeMap<String, String>,
    #[serde(default)]
    pub no_cache: bool,
}

impl BuildParams {
    pub fn args(self) -> Result<Args> {
        Args::new(&["build"])
            .flag("-t", Some(self.tag))
            .flag("-f", self.dockerfile)
            .flag("--target", self.target)
            .flag("--platform", self.platform)
            .flags("--build-arg", pairs(self.build_args))
            .switch("--no-cache", self.no_cache)
            .value("context", &self.context)
    }
}

#[derive(Deserialize, JsonSchema)]
pub struct NetworkParams {
    pub action: NetworkAction,
    pub name: String,
    /// For `connect` and `disconnect`.
    pub container: Option<String>,
    /// For `create`, such as `10.5.0.0/16`.
    pub subnet: Option<String>,
    /// For `create`: no access to the outside.
    #[serde(default)]
    pub internal: bool,
}

#[derive(Deserialize, JsonSchema, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum NetworkAction {
    Create,
    Remove,
    Connect,
    Disconnect,
}

impl NetworkParams {
    pub fn args(self) -> Result<Args> {
        let name = |args: Args| args.value("name", &self.name);
        let container = || required(&self.container, "container");
        match self.action {
            NetworkAction::Create => name(
                Args::new(&["network", "create"])
                    .flag("--subnet", self.subnet.as_ref())
                    .switch("--internal", self.internal),
            ),
            NetworkAction::Remove => name(Args::new(&["network", "rm"])),
            NetworkAction::Connect => {
                name(Args::new(&["network", "connect"]))?.value("container", container()?)
            }
            NetworkAction::Disconnect => {
                name(Args::new(&["network", "disconnect"]))?.value("container", container()?)
            }
        }
    }
}

#[derive(Deserialize, JsonSchema)]
pub struct VolumeParams {
    pub action: VolumeAction,
    pub name: String,
}

#[derive(Deserialize, JsonSchema, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum VolumeAction {
    Create,
    /// Deletes the data in it.
    Remove,
}

impl VolumeParams {
    pub fn args(self) -> Result<Args> {
        Args::new(match self.action {
            VolumeAction::Create => &["volume", "create"],
            VolumeAction::Remove => &["volume", "rm"],
        })
        .value("name", &self.name)
    }
}

#[derive(Deserialize, JsonSchema)]
pub struct PruneParams {
    pub kind: PruneKind,
    /// Also images that have a tag, and volumes that have a name. Ignored for
    /// containers and networks.
    #[serde(default)]
    pub all: bool,
}

#[derive(Deserialize, JsonSchema, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum PruneKind {
    /// Every stopped container.
    Containers,
    Images,
    Networks,
    Volumes,
    BuildCache,
}

impl PruneParams {
    pub fn args(self) -> Args {
        let (kind, takes_all) = match self.kind {
            PruneKind::Containers => ("container", false),
            PruneKind::Images => ("image", true),
            PruneKind::Networks => ("network", false),
            PruneKind::Volumes => ("volume", true),
            PruneKind::BuildCache => ("builder", true),
        };
        Args::new(&[kind, "prune", "--force"]).switch("--all", self.all && takes_all)
    }
}

// ---- Compose, Kubernetes, machines ----

#[derive(Deserialize, JsonSchema)]
pub struct ComposeParams {
    pub action: ComposeAction,
    /// Absolute path of the folder with the Compose file.
    pub project_dir: PathBuf,
    /// Compose files, when not the default one in `project_dir`.
    #[serde(default)]
    pub files: Vec<String>,
    /// Only these services; all of them when empty.
    #[serde(default)]
    pub services: Vec<String>,
}

#[derive(Deserialize, JsonSchema, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum ComposeAction {
    /// Create and start, in the background.
    Up,
    /// Stop and remove the containers and networks. Volumes stay.
    Down,
    Ps,
    Logs,
    Start,
    Stop,
    Restart,
    Build,
    Pull,
}

impl ComposeParams {
    pub fn args(&self) -> Result<Args> {
        let action: &[&str] = match self.action {
            ComposeAction::Up => &["up", "--detach"],
            ComposeAction::Down => &["down"],
            ComposeAction::Ps => &["ps", "--all"],
            ComposeAction::Logs => &["logs", "--no-color", "--tail", "100"],
            ComposeAction::Start => &["start"],
            ComposeAction::Stop => &["stop"],
            ComposeAction::Restart => &["restart"],
            ComposeAction::Build => &["build"],
            ComposeAction::Pull => &["pull"],
        };
        let args = Args::new(&["compose"])
            .flags("-f", &self.files)
            .rest(action.iter().map(|w| (*w).to_owned()));
        self.services
            .iter()
            .try_fold(args, |args, service| args.value("service", service))
    }
}

#[derive(Deserialize, JsonSchema)]
pub struct KubernetesParams {
    pub action: KubernetesAction,
}

#[derive(Deserialize, JsonSchema, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum KubernetesAction {
    Status,
    Start,
    Stop,
    /// Deletes the cluster and everything in it.
    Delete,
}

impl KubernetesParams {
    pub fn args(self) -> Args {
        Args::new(match self.action {
            KubernetesAction::Status => &["k8s", "status"],
            KubernetesAction::Start => &["k8s", "start"],
            KubernetesAction::Stop => &["k8s", "stop"],
            KubernetesAction::Delete => &["k8s", "delete"],
        })
    }
}

#[derive(Deserialize, JsonSchema)]
pub struct MachineParams {
    pub action: MachineAction,
    pub name: String,
    /// For `create`: `ubuntu`, `debian`, `alpine`, `fedora`, `arch`, `rocky`
    /// or `opensuse`.
    pub distro: Option<String>,
    /// For `create`: boot systemd as init.
    #[serde(default)]
    pub systemd: bool,
    /// For `exec`: shell command, run with `/bin/sh -c`.
    pub command: Option<String>,
}

#[derive(Deserialize, JsonSchema, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum MachineAction {
    Create,
    Exec,
    Start,
    Stop,
    Restart,
    /// Deletes the machine and its files.
    Delete,
}

impl MachineParams {
    pub fn args(self) -> Result<Args> {
        let named = |verb| Args::new(&["machine", verb]).value("name", &self.name);
        match self.action {
            MachineAction::Create => Ok(named("create")?
                .flag("--distro", self.distro)
                .switch("--systemd", self.systemd)),
            MachineAction::Exec => {
                let command = required(&self.command, "command")?.to_owned();
                Ok(named("shell")?.rest(["--".to_owned()]).rest(shell(command)))
            }
            MachineAction::Start => named("start"),
            MachineAction::Stop => named("stop"),
            MachineAction::Restart => named("restart"),
            MachineAction::Delete => named("delete"),
        }
    }
}

// ---- Kiri itself ----

#[derive(Deserialize, JsonSchema)]
pub struct EngineParams {
    pub action: EngineAction,
}

#[derive(Deserialize, JsonSchema, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum EngineAction {
    Start,
    /// Stops every running container too.
    Stop,
    Restart,
    /// Gives unused VM disk space back to this computer.
    ReclaimStorage,
}

impl EngineParams {
    pub fn args(self) -> Args {
        Args::new(match self.action {
            EngineAction::Start => &["engine", "start"],
            EngineAction::Stop => &["engine", "stop"],
            EngineAction::Restart => &["engine", "restart"],
            EngineAction::ReclaimStorage => &["storage", "reclaim"],
        })
    }
}

#[derive(Deserialize, JsonSchema)]
pub struct UsbParams {
    pub action: UsbAction,
    /// Location, `vendor:product`, or part of the name, from `kiri_status`
    /// with `usb_devices`.
    pub device: String,
}

#[derive(Deserialize, JsonSchema, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum UsbAction {
    Attach,
    Detach,
}

impl UsbParams {
    pub fn args(self) -> Result<Args> {
        Args::new(match self.action {
            UsbAction::Attach => &["usb", "attach"],
            UsbAction::Detach => &["usb", "detach"],
        })
        .value("device", &self.device)
    }
}

#[derive(Deserialize, JsonSchema)]
pub struct ImportParams {
    /// `orbstack` (Mac only) or `desktop-linux` (Docker Desktop).
    pub source: String,
    /// Only list what would come over.
    #[serde(default = "default_true")]
    pub dry_run: bool,
}

fn default_true() -> bool {
    true
}

impl ImportParams {
    pub fn args(self) -> Result<Args> {
        Ok(Args::new(&["import"])
            .value("source", &self.source)?
            .switch("--list", self.dry_run))
    }
}

#[derive(Deserialize, JsonSchema)]
pub struct ConfigureParams {
    pub setting: Setting,
    /// The words after the setting, one per item.
    pub args: Vec<String>,
}

#[derive(Deserialize, JsonSchema, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum Setting {
    /// Ports of the `*.kiri.local` routers: `set --http N --https N`, or `reset`.
    Domains,
    /// `set --http URL --https URL --no-proxy LIST`, `system`, or `off`.
    Proxy,
    /// Address pool of new networks: `set CIDR`, or `reset`.
    Addresses,
    /// `insecure add|remove HOST`, or `mirror add|remove URL`.
    Registry,
    /// Builder of `kiri build`: `use forge`, or `use buildkit`.
    Builder,
    /// Engine `docker build` runs on: `kiri`, or `docker`.
    BuildWith,
    /// `set --lan on|off --port N --version TAG`.
    Kubernetes,
    /// Mac only: `set --shared-nat on|off`.
    Vm,
}

impl ConfigureParams {
    pub fn args(self) -> Result<Args> {
        // The first word is checked, so this tool cannot reach other commands:
        // `kiri builder` for one also takes all of Docker's builder commands.
        let (command, verbs): (&str, &[&str]) = match self.setting {
            Setting::Domains => ("domains", &["set", "reset"]),
            Setting::Proxy => ("proxy", &["set", "system", "off"]),
            Setting::Addresses => ("addresses", &["set", "reset"]),
            Setting::Registry => ("registry", &["insecure", "mirror"]),
            Setting::Builder => ("builder", &["use"]),
            Setting::BuildWith => ("build-with", &["kiri", "docker"]),
            Setting::Kubernetes => ("k8s", &["set"]),
            Setting::Vm => ("vm", &["set"]),
        };
        ensure!(
            self.args
                .first()
                .is_some_and(|verb| verbs.contains(&verb.as_str())),
            "args must start with one of: {}",
            verbs.join(", ")
        );
        Ok(Args::new(&[command]).rest(self.args))
    }
}

fn shell(command: String) -> [String; 3] {
    ["/bin/sh".into(), "-c".into(), command]
}

fn megabytes(n: u32) -> String {
    format!("{n}m")
}

fn pairs(map: BTreeMap<String, String>) -> impl Iterator<Item = String> {
    map.into_iter().map(|(key, value)| format!("{key}={value}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rmcp::serde_json::{Value, from_value, json};

    fn parse<T: for<'a> Deserialize<'a>>(value: Value) -> T {
        from_value(value).unwrap()
    }

    #[test]
    fn run_container() {
        let p: RunParams = parse(json!({
            "image": "nginx", "command": ["nginx", "-g", "daemon off;"], "name": "web",
            "ports": ["127.0.0.1:8080:80"], "env": {"A": "1", "B": "x y"},
            "volumes": ["data:/data"], "memory_mb": 64, "cpus": 0.5
        }));
        assert_eq!(
            p.args().unwrap().line(),
            "run -d --name web -p 127.0.0.1:8080:80 -e A=1 -e B=x y -v data:/data \
             --memory 64m --cpus 0.5 nginx nginx -g daemon off;"
        );
        let p: RunParams = parse(json!({"image": "--privileged"}));
        assert!(p.args().is_err());
    }

    #[test]
    fn modify_container_renames_or_updates() {
        let args = |v| parse::<ModifyParams>(v).args();
        assert_eq!(
            args(json!({"container": "a", "new_name": "b"}))
                .unwrap()
                .line(),
            "rename a b"
        );
        assert_eq!(
            args(json!({"container": "a", "memory_mb": 64}))
                .unwrap()
                .line(),
            "update --memory 64m --memory-swap 64m a"
        );
        // `kiri update` without a change would update Kiri itself.
        assert!(args(json!({"container": "a"})).is_err());
        assert!(args(json!({"container": "a", "new_name": "b", "cpus": 1})).is_err());
    }

    #[test]
    fn actions_ask_for_what_they_need() {
        let args = |v| parse::<ImageParams>(v).args();
        assert_eq!(
            args(json!({"action": "commit", "container": "web", "image": "web:1"}))
                .unwrap()
                .line(),
            "commit web web:1"
        );
        let error = args(json!({"action": "tag", "image": "a"})).unwrap_err();
        assert_eq!(error.to_string(), "this action needs `target`");
    }

    #[test]
    fn machine_exec_and_compose() {
        let p: MachineParams =
            parse(json!({"action": "exec", "name": "dev", "command": "uname -a"}));
        assert_eq!(
            p.args().unwrap().line(),
            "machine shell dev -- /bin/sh -c uname -a"
        );
        let p: ComposeParams = parse(json!({
            "action": "up", "project_dir": "/app", "files": ["a.yml", "b.yml"], "services": ["db"]
        }));
        assert_eq!(
            p.args().unwrap().line(),
            "compose -f a.yml -f b.yml up --detach db"
        );
    }

    #[test]
    fn prune_never_asks_and_passes_all_only_where_it_exists() {
        let args = |v| parse::<PruneParams>(v).args().line();
        assert_eq!(
            args(json!({"kind": "images", "all": true})),
            "image prune --force --all"
        );
        assert_eq!(
            args(json!({"kind": "containers", "all": true})),
            "container prune --force"
        );
    }

    #[test]
    fn configure_reaches_only_its_own_commands() {
        let args = |v| parse::<ConfigureParams>(v).args();
        assert_eq!(
            args(json!({"setting": "builder", "args": ["use", "forge"]}))
                .unwrap()
                .line(),
            "builder use forge"
        );
        assert!(args(json!({"setting": "builder", "args": ["prune", "-af"]})).is_err());
        assert!(args(json!({"setting": "proxy", "args": []})).is_err());
    }
}
