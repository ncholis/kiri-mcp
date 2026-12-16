<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/banner-dark.svg">
  <img src="assets/banner-light.svg" alt="kiri-mcp" width="560">
</picture>

### Plug your AI coding agent into the Kiri container runtime

Your agent can run code in throwaway sandboxes, build images, and manage<br>
Compose, Kubernetes and Linux machines, all through one MCP server.

![Status](https://img.shields.io/badge/status-beta-D2571F)
![Rust](https://img.shields.io/badge/Rust-2024-B7410E?logo=rust&logoColor=white)
![MCP](https://img.shields.io/badge/MCP-stdio-1B2733)
![Tools](https://img.shields.io/badge/tools-26-E3A72F)
![Platform](https://img.shields.io/badge/macOS%20%7C%20Windows%20%7C%20Linux-6B7A8C)
[![License](https://img.shields.io/badge/license-Apache--2.0-1B2733)](LICENSE)

[Get started](#get-started) · [Usage](#usage) · [Tools](#tools) · [Security](#security) · [Troubleshooting](#troubleshooting) · [How it works](#how-it-works) · [Development](#development)

</div>

> [!NOTE]
> **kiri-mcp is in beta.** It has been tested against a simulated Kiri, not yet against a real installation, so expect rough edges and changes. Kiri itself is also [in beta](https://runkiri.com/). Please [report problems](https://github.com/ncholis/kiri-mcp/issues).

---

Ask your agent as you normally would:

> Run this script on Python 3.13 without internet access.

The agent calls `sandbox_exec`, and the container is already gone when the answer arrives:

```jsonc
{ "image": "python:3.13-alpine", "command": "python -c 'print(sum(range(10)))'" }
```

```text
exit code: 0
--- stdout ---
45
```

A container on Kiri starts and exits in about 2.5 ms through the Docker API ([the Kiri project's own figure](https://github.com/libracoder/kiri#readme)), so a fresh container for every command still feels light.

## Get started

**1. Install [Kiri](https://github.com/libracoder/kiri) and make sure it is running.**

**2. Install this server** (needs [Rust](https://rustup.rs)):

```sh
cargo install --git https://github.com/ncholis/kiri-mcp
```

**3. Add it to your MCP client.** For Claude Desktop, Cursor, Claude Code's `.mcp.json` and other clients that use the `mcpServers` format:

```json
{
  "mcpServers": {
    "kiri": {
      "command": "kiri-mcp"
    }
  }
}
```

Or with the Claude Code CLI:

```sh
claude mcp add kiri -- kiri-mcp
```

<details>
<summary>Your client cannot find <code>kiri-mcp</code> or <code>kiri</code>?</summary>

<br>

Desktop apps often run with a short `PATH`. Give the full paths instead:

```json
{
  "mcpServers": {
    "kiri": {
      "command": "C:\\Users\\name\\.cargo\\bin\\kiri-mcp.exe",
      "env": {
        "KIRI_BIN": "C:\\path\\to\\kiri.exe"
      }
    }
  }
}
```

| Variable | Purpose |
|---|---|
| `KIRI_BIN` | Full path of the `kiri` command |
| `DOCKER_HOST` | Fallback endpoint when Kiri's socket is not found |

</details>

## Usage

### Check the connection

Restart your MCP client after adding the server, then ask:

> Check the status of the Kiri engine, then run `echo hello` in a sandbox.

The first part uses the `kiri` command and the second the Docker API, so this tests both connections. If one fails, see [Troubleshooting](#troubleshooting).

### Ask in plain language

You do not call the tools yourself. Say what you want, and the agent picks the tool:

| You ask | Tool |
|---|---|
| "Run `python -V` in `python:3.13-alpine`" | `sandbox_exec` |
| "Look up the latest React version with npm in a sandbox, with internet access" | `sandbox_exec` with `network: true` |
| "Start Redis on port 6379, for this computer only" | `run_container` |
| "Why did the `web` container stop?" | `container_logs`, `inspect` |
| "Build an image from `/home/me/app` and call it `app:dev`" | `build_image` |
| "Bring up the Compose project in `/home/me/app`" | `compose` |
| "Does `nginx:latest` have known vulnerabilities?" | `scan_image` |
| "Create an Ubuntu machine called `dev` and install git in it" | `machine` |

Give absolute paths for folders on your computer. The server does not know which folder you are working in.

### Run something once

`sandbox_exec` is for code you want to try, test or do not trust. Only `command` is required:

```json
{
  "command": "pip install --quiet requests && python -c 'import requests; print(requests.__version__)'",
  "image": "python:3.13-alpine",
  "network": true,
  "memory_mb": 512,
  "timeout_secs": 120
}
```

| Parameter | Default | Meaning |
|---|---|---|
| `command` | | Shell command, run with `/bin/sh -c` |
| `image` | `alpine:latest` | Any image that contains `/bin/sh`. It is pulled if missing |
| `network` | `false` | Internet access |
| `memory_mb` | `256` | Memory limit, 6 to 8192 |
| `timeout_secs` | `30` | Time limit, 1 to 600. Pulling the image does not count |

Every call starts from a clean container, so files from one call are gone in the next. Put steps that depend on each other in one command.

### Keep something running

`run_container` is for services such as databases and web servers. They run in the background until you stop them:

```json
{
  "image": "postgres:17",
  "name": "db",
  "ports": ["127.0.0.1:5432:5432"],
  "env": { "POSTGRES_PASSWORD": "dev-only" },
  "volumes": ["db-data:/var/lib/postgresql/data"],
  "memory_mb": 512
}
```

Start a port with `127.0.0.1:` to keep it on your computer. Without it, the port is open to your whole network.

From there, `exec_in_container` runs commands in it, `container_logs` shows its output, and `manage_container` stops or removes it. A container must be stopped before it can be removed. The volume stays until you remove it with `manage_volume`.

### Share a local service

> Share port 3000 with the passcode `blue-river`, and stop sharing when I say so.

`share` gives you a public address. Sign in once in a terminal first, with `kiri share login`. Without a passcode, anyone with the address can open it. Sharing ends when the MCP server closes.

## Tools

### Containers

| Tool | What it does |
|---|---|
| `sandbox_exec` | Run one command in a new container, then delete the container |
| `run_container` | Run a service in the background, with ports, volumes, environment and resource limits |
| `exec_in_container` | Run a command in a running container |
| `list_containers` | List containers with their status and ports |
| `container_logs` | Show the last log lines |
| `manage_container` | Start, stop, restart, kill, pause, unpause, remove |
| `modify_container` | Rename, or change the memory limit, CPU limit and restart policy |
| `copy_files` | Copy files between your computer and a container |

### Images, networks and volumes

| Tool | What it does |
|---|---|
| `build_image` | Build an image from a Dockerfile |
| `manage_image` | Pull, push, tag, remove, commit, save, load |
| `search_images` | Search Docker Hub |
| `scan_image` | Find known vulnerabilities in an image |
| `manage_network` | Create, remove, connect, disconnect |
| `manage_volume` | Create and remove volumes |
| `list_resources` | List images, networks, volumes, machines and Compose projects |
| `inspect` | Configuration, stats, processes, file changes, ports and image history |
| `prune` | Delete everything that is unused |

### Compose, Kubernetes and Linux machines

| Tool | What it does |
|---|---|
| `compose` | Up, down, ps, logs, start, stop, restart, build, pull |
| `kubernetes` | Kiri's single-node cluster: status, start, stop, delete |
| `machine` | Linux machines: create, run commands, start, stop, restart, delete |

### Kiri itself

| Tool | What it does |
|---|---|
| `kiri_status` | Engine state, version, `doctor`, logs, disk usage and settings |
| `engine` | Start, stop, restart, and reclaim disk space |
| `configure` | Local domains, proxy, registries, network addresses, builder, Kubernetes, VM |
| `share` | Put a local port or a container on the internet with Kiri Share |
| `usb` | Attach USB devices to containers (beta) |
| `import_resources` | Bring images, volumes and containers over from OrbStack or Docker Desktop |

<details>
<summary>Left out on purpose</summary>

<br>

- Signing in to a registry or Kiri Share, so that no password passes through the agent. Do this yourself in a terminal.
- Interactive commands: `attach`, shells and the `kiri ui` window.
- Commands that never end on their own, such as `events`.
- Installing Kiri updates and plugins. The agent can only check for a new version.
- `kiri bench`, `kiri node`, and internal commands such as `daemon` and `raw`.

</details>

## Security

`sandbox_exec` is restricted from the start:

| Limit | Default | Range |
|---|---|---|
| Network | off | `network: true` uses the bridge network |
| Memory | 256 MB, no extra swap | 6 to 8192 MB |
| Time | 30 seconds | 1 to 600 seconds |
| Processes | 256 | fixed |
| `no-new-privileges` | on | fixed |
| Folders of your computer | none mounted | fixed |

> [!WARNING]
> These limits apply to `sandbox_exec` only. The other tools amount to access to the Docker socket: `run_container` can mount folders of your computer, `copy_files` can overwrite files, and `share` can open a local service to the internet. Allow automatically only the tools you trust your agent with.

Suggested permissions in your MCP client:

| Permission | Tools |
|---|---|
| Fine to allow automatically (read-only) | `list_containers`, `container_logs`, `list_resources`, `inspect`, `kiri_status`, `search_images` |
| Up to you | `sandbox_exec` (the agent can ask for `network: true`), `scan_image` |
| Ask every time | everything else, above all `share`, `prune`, `configure`, `run_container` and `copy_files` |

`inspect` and `container_logs` can reveal secrets kept in environment variables or logs.

## Troubleshooting

| Message | What to do |
|---|---|
| `Cannot reach the Kiri daemon` | Open the Kiri app or run `kiri start`, then ask again |
| ``Cannot find the `kiri` command`` | Set `KIRI_BIN` to the full path of `kiri`, as shown in [Get started](#get-started) |
| `timed out after 30 s, killed` | Ask for a higher `timeout_secs` |
| `hit the 256 MB memory limit` | Ask for a higher `memory_mb` |
| `could not pull …` | Check the image name and your connection. For a private registry, run `kiri login` in a terminal, then ask the agent to pull the image with `manage_image` first |
| `[... N bytes omitted ...]` | The output was too long. Ask for a narrower command, such as one with `grep` or `tail` |

For anything else, ask the agent to run `kiri_status` with `doctor`, or run `kiri doctor` yourself.

## How it works

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/architecture-dark.svg">
    <img src="assets/architecture-light.svg" alt="An AI agent talks to the kiri-mcp server over MCP stdio. sandbox_exec and the container tools call the Kiri engine through the Docker API. The other 22 tools run the kiri command, which passes the work to the engine. Sandbox containers are deleted when done; service containers keep running." width="720">
  </picture>
</p>

- `sandbox_exec`, `list_containers`, `container_logs` and `manage_container` use the Docker API directly, with no extra process.
- The other tools call the `kiri` command with typed arguments, never through a shell.
- Container and command output is limited to 4000 characters. The middle is cut, so the start and the end stay visible.

### Finding the socket

The endpoints are tried in order on every call, and the first one that answers is used:

| Order | macOS and Linux | Windows |
|---|---|---|
| 1 | `~/.kiri/run/docker.sock` | `npipe:////./pipe/kiri` |
| 2 | `/run/kiri/docker.sock` (daemon running as root) | |
| 3 | `DOCKER_HOST`, or else `/var/run/docker.sock` | `DOCKER_HOST`, or else `npipe:////./pipe/docker_engine` |

If Kiri is stopped but another Docker engine answers at the last step, the four Docker API tools run there. `DOCKER_HOST` supports `unix://`, `npipe://`, `tcp://` and `http://`, without TLS or SSH.

If nothing answers, the agent gets the list of endpoints that were tried. Run `kiri start` and try again; the MCP server does not need a restart.

### Cleaning up

Sandboxes are deleted when they finish, time out or are cancelled, and when the server closes (up to about 5 seconds after stdin closes). Shares also stop when the server closes.

If the server is killed by force (SIGKILL, or Task Manager on Windows), running sandboxes and shares can be left behind. Find sandboxes with:

```sh
kiri ps -a --filter label=kiri-mcp.session
```

For shares, end any `kiri share` process that is still running.

## Development

```sh
cargo test                # without Kiri
cargo test -- --ignored   # with Kiri running
```

```text
src/
├── main.rs           startup and shutdown
├── server.rs         MCP tool definitions
├── commands.rs       tool parameters and kiri arguments
├── cli.rs            runs kiri commands
├── share.rs          active shares
├── connection.rs     finds the Kiri endpoint
├── sandbox.rs        sandbox_exec
├── containers.rs     list, manage, logs
└── output.rs         output shortening
```

## License

[Apache-2.0](LICENSE), copyright 2026 ncholis. The licence does not cover the logo or the name "Kiri".

---

<div align="center">
<sub>A community project, not affiliated with or endorsed by the Kiri project.<br>The name "Kiri" belongs to the <a href="https://github.com/libracoder/kiri">Kiri project</a>. The kiri-mcp logo is adapted from the Kiri logo; the rights to the original stay with them.</sub>
</div>
