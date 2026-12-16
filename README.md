<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/banner-dark.svg">
  <img src="assets/banner-light.svg" alt="kiri-mcp" width="560">
</picture>

### Colokkan AI coding agent ke container runtime Kiri

Agent Anda bisa menjalankan kode di sandbox sekali pakai, membangun image,<br>
mengelola Compose, Kubernetes, dan mesin Linux, semuanya lewat satu server MCP.

![Rust](https://img.shields.io/badge/Rust-2024-B7410E?logo=rust&logoColor=white)
![MCP](https://img.shields.io/badge/MCP-stdio-1B2733)
![Tools](https://img.shields.io/badge/tools-26-E3A72F)
![Platform](https://img.shields.io/badge/macOS%20%7C%20Windows%20%7C%20Linux-6B7A8C)

[Mulai](#mulai) · [Tools](#tools) · [Keamanan](#keamanan) · [Cara kerja](#cara-kerja) · [Pengembangan](#pengembangan)

</div>

---

Tanya agent Anda seperti biasa:

> Coba jalankan skrip ini di Python 3.13 tanpa akses internet.

Agent memanggil `sandbox_exec`, dan container-nya sudah terhapus saat jawabannya sampai:

```jsonc
{ "image": "python:3.13-alpine", "command": "python -c 'print(sum(range(10)))'" }
```

```text
exit code: 0
--- stdout ---
45
```

Container di Kiri mulai dan selesai dalam sekitar 2,5 ms lewat Docker API ([angka dari proyek Kiri](https://github.com/libracoder/kiri#readme)), jadi satu container untuk setiap perintah tetap terasa ringan.

## Mulai

**1. Pasang [Kiri](https://github.com/libracoder/kiri) dan pastikan berjalan.**

**2. Pasang server ini** (butuh [Rust](https://rustup.rs)), dari folder repo:

```sh
cargo install --path .
```

**3. Daftarkan di client MCP Anda.** Untuk Claude Desktop, Cursor, `.mcp.json` milik Claude Code, dan client lain dengan format `mcpServers`:

```json
{
  "mcpServers": {
    "kiri": {
      "command": "kiri-mcp"
    }
  }
}
```

Atau lewat CLI Claude Code:

```sh
claude mcp add kiri -- kiri-mcp
```

<details>
<summary>Client tidak menemukan <code>kiri-mcp</code> atau <code>kiri</code>?</summary>

<br>

Aplikasi desktop sering berjalan dengan `PATH` yang pendek. Isi path lengkapnya:

```json
{
  "mcpServers": {
    "kiri": {
      "command": "C:\\Users\\nama\\.cargo\\bin\\kiri-mcp.exe",
      "env": {
        "KIRI_BIN": "C:\\path\\ke\\kiri.exe"
      }
    }
  }
}
```

| Variabel | Fungsi |
|---|---|
| `KIRI_BIN` | Path lengkap perintah `kiri` |
| `DOCKER_HOST` | Endpoint cadangan jika socket Kiri tidak ditemukan |

</details>

## Tools

### Container

| Tool | Fungsi |
|---|---|
| `sandbox_exec` | Menjalankan satu perintah di container baru, lalu menghapusnya |
| `run_container` | Menjalankan layanan di latar belakang, dengan port, volume, env, dan batas sumber daya |
| `exec_in_container` | Menjalankan perintah di container yang sedang berjalan |
| `list_containers` | Daftar container dengan status dan port |
| `container_logs` | Baris log terakhir |
| `manage_container` | Start, stop, restart, kill, pause, unpause, hapus |
| `modify_container` | Ganti nama, atau ubah batas memori, CPU, dan kebijakan restart |
| `copy_files` | Menyalin file antara komputer Anda dan container |

### Image, jaringan, dan volume

| Tool | Fungsi |
|---|---|
| `build_image` | Membangun image dari Dockerfile |
| `manage_image` | Pull, push, tag, hapus, commit, save, load |
| `search_images` | Mencari image di Docker Hub |
| `scan_image` | Mencari kerentanan yang sudah dikenal di image |
| `manage_network` | Buat, hapus, sambungkan, putuskan |
| `manage_volume` | Buat dan hapus volume |
| `list_resources` | Daftar image, jaringan, volume, mesin, dan proyek Compose |
| `inspect` | Konfigurasi, statistik, proses, perubahan file, port, dan riwayat image |
| `prune` | Menghapus semua yang tidak terpakai |

### Compose, Kubernetes, dan mesin Linux

| Tool | Fungsi |
|---|---|
| `compose` | Up, down, ps, logs, start, stop, restart, build, pull |
| `kubernetes` | Cluster satu node milik Kiri: status, start, stop, hapus |
| `machine` | Mesin Linux: buat, jalankan perintah, start, stop, restart, hapus |

### Kiri

| Tool | Fungsi |
|---|---|
| `kiri_status` | Status engine, versi, `doctor`, log, pemakaian disk, dan pengaturan |
| `engine` | Start, stop, restart, dan mengembalikan ruang disk |
| `configure` | Domain lokal, proxy, registry, alamat jaringan, builder, Kubernetes, VM |
| `share` | Membuka port lokal atau container ke internet lewat Kiri Share |
| `usb` | Menyambungkan perangkat USB ke container (beta) |
| `import_resources` | Memindahkan image, volume, dan container dari OrbStack atau Docker Desktop |

<details>
<summary>Yang sengaja tidak tersedia</summary>

<br>

- `login` ke registry atau Kiri Share, supaya kata sandi tidak lewat agent. Jalankan sendiri di terminal.
- Perintah interaktif: `attach`, shell, dan jendela `kiri ui`.
- Perintah yang tidak berhenti sendiri, seperti `events`.
- Memasang pembaruan Kiri dan plugin. Agent hanya bisa memeriksa apakah ada versi baru.
- `kiri bench`, `kiri node`, dan perintah internal seperti `daemon` dan `raw`.

</details>

## Keamanan

`sandbox_exec` dibatasi sejak awal:

| Batas | Default | Rentang |
|---|---|---|
| Jaringan | mati | `network: true` memakai bridge |
| Memori | 256 MB, tanpa swap tambahan | 6 sampai 8192 MB |
| Waktu | 30 detik | 1 sampai 600 detik |
| Proses | 256 | tetap |
| `no-new-privileges` | aktif | tetap |
| Folder komputer Anda | tidak ada yang di-mount | tetap |

> [!WARNING]
> Batas itu hanya berlaku untuk `sandbox_exec`. Tool lain setara dengan akses ke socket Docker: `run_container` bisa me-mount folder komputer Anda, `copy_files` bisa menimpa file, dan `share` bisa membuka layanan lokal ke internet. Izinkan otomatis hanya tool yang Anda percayakan ke agent.

Saran izin di client MCP Anda:

| Izin | Tool |
|---|---|
| Aman diizinkan otomatis (hanya membaca) | `list_containers`, `container_logs`, `list_resources`, `inspect`, `kiri_status`, `search_images` |
| Terserah Anda | `sandbox_exec` (agent bisa meminta `network: true`), `scan_image` |
| Minta persetujuan setiap kali | semua yang lain, terutama `share`, `prune`, `configure`, `run_container`, dan `copy_files` |

`inspect` dan `container_logs` bisa memperlihatkan rahasia yang tersimpan di variabel lingkungan atau log.

## Cara kerja

```mermaid
flowchart LR
    A[AI agent] <-->|MCP, stdio| B[kiri-mcp]
    B -->|Docker API| C[Engine Kiri]
    B -->|perintah kiri| D[kiri CLI]
    D --> C
    C --> E[Container]
```

- `sandbox_exec`, `list_containers`, `container_logs`, dan `manage_container` memakai Docker API langsung, tanpa proses tambahan.
- Tool lainnya memanggil perintah `kiri` dengan argumen bertipe, tanpa shell.
- Output maksimal 4000 karakter. Bagian tengah yang dipotong, jadi awal dan akhirnya tetap terlihat.

### Deteksi socket

Endpoint dicoba berurutan pada setiap panggilan, dan yang pertama menjawab dipakai:

| Urutan | macOS dan Linux | Windows |
|---|---|---|
| 1 | `~/.kiri/run/docker.sock` | `npipe:////./pipe/kiri` |
| 2 | `/run/kiri/docker.sock` (daemon sebagai root) | |
| 3 | `DOCKER_HOST`, atau `/var/run/docker.sock` | `DOCKER_HOST`, atau `npipe:////./pipe/docker_engine` |

Jika Kiri mati tetapi Docker lain menjawab di urutan terakhir, keempat tool Docker API berjalan di sana. `DOCKER_HOST` mendukung `unix://`, `npipe://`, `tcp://`, dan `http://`, tanpa TLS atau SSH.

Jika tidak ada yang menjawab, agent menerima daftar endpoint yang dicoba. Jalankan `kiri start`, lalu ulangi; server MCP tidak perlu di-restart.

### Membersihkan sisa

Sandbox dihapus setelah selesai, timeout, dibatalkan, atau server ditutup (sampai sekitar 5 detik setelah stdin ditutup). Share juga berhenti saat server ditutup.

Jika server dimatikan paksa (SIGKILL, atau Task Manager di Windows), sandbox dan share yang sedang berjalan bisa tertinggal. Cari sandbox dengan:

```sh
kiri ps -a --filter label=kiri-mcp.session
```

Untuk share, hentikan proses `kiri share` yang tersisa.

## Pengembangan

```sh
cargo test                # tanpa Kiri
cargo test -- --ignored   # dengan Kiri yang sedang berjalan
```

```text
src/
├── main.rs           start dan shutdown
├── server.rs         definisi tool MCP
├── commands.rs       parameter tool dan argumen kiri
├── cli.rs            menjalankan perintah kiri
├── share.rs          share yang sedang aktif
├── connection.rs     deteksi endpoint Kiri
├── sandbox.rs        sandbox_exec
├── containers.rs     list, manage, logs
└── output.rs         pemotongan output
```

---

<div align="center">
<sub>Proyek komunitas, tidak berafiliasi dengan atau didukung oleh proyek Kiri.<br>Nama "Kiri" milik <a href="https://github.com/libracoder/kiri">proyek Kiri</a>. Logo kiri-mcp diadaptasi dari logo Kiri; hak atas logo aslinya tetap milik mereka.</sub>
</div>
