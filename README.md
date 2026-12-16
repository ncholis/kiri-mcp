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

[Get started](#get-started) · [Tools](#tools) · [Security](#security) · [How it works](#how-it-works) · [Development](#development)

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
