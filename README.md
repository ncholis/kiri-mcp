# kiri-mcp

Server [MCP](https://modelcontextprotocol.io) (stdio) yang menghubungkan AI coding agent ke container runtime [Kiri](https://github.com/libracoder/kiri). Agent bisa menjalankan perintah di container sekali pakai dan mengelola container yang sudah ada.

## Instalasi

Butuh Rust dan Kiri yang sedang berjalan.

```sh
cargo install --path .
```

## Konfigurasi `mcpServers`

Untuk client yang memakai format `mcpServers` (Claude Desktop, Cursor, `.mcp.json` milik Claude Code, dan lainnya):

```json
{
  "mcpServers": {
    "kiri": {
      "command": "kiri-mcp"
    }
  }
}
```

Jika `~/.cargo/bin` tidak ada di `PATH` client, isi `command` dengan path lengkap, misalnya `C:\\Users\\nama\\.cargo\\bin\\kiri-mcp.exe`. Untuk memakai endpoint lain saat Kiri tidak ditemukan, tambahkan `"env": { "DOCKER_HOST": "unix:///path/ke/docker.sock" }`.

Claude Code lewat CLI:

```sh
claude mcp add kiri -- kiri-mcp
```

## Tools

| Tool | Parameter | Fungsi |
|---|---|---|
| `sandbox_exec` | `command`, `image`, `network`, `memory_mb`, `timeout_secs` | Menjalankan perintah shell di container baru, lalu menghapusnya |
| `list_containers` | `all` (default `true`) | Daftar container dengan status dan port |
| `manage_container` | `container`, `action`: `start`, `stop`, `restart`, `remove` | Mengelola satu container; `remove` hanya untuk container yang sudah berhenti |
| `container_logs` | `container`, `lines` (default `100`) | Baris log terakhir |

Hasil `sandbox_exec` dan `container_logs` maksimal 4000 karakter. Jika lebih panjang, bagian tengahnya dipotong, jadi awal dan akhir output tetap terlihat.

### Batas keamanan `sandbox_exec`

| Batas | Default | Rentang |
|---|---|---|
| `network` | `false` (mode `none`) | `true` memakai jaringan bridge |
| `memory_mb` | `256`, tanpa swap tambahan | 6 sampai 8192 |
| `timeout_secs` | `30` | 1 sampai 600 |
| Jumlah proses | 256 | tetap |
| `no-new-privileges` | aktif | tetap |

Tidak ada folder host yang di-mount ke sandbox. Image yang belum ada akan di-pull oleh daemon (maksimal 5 menit, di luar `timeout_secs`), juga saat `network` bernilai `false`.

Batas ini dipilih oleh agent di setiap panggilan. Jika `network: true` perlu disetujui manusia, atur izin tool di client MCP Anda. `manage_container` berlaku untuk semua container di daemon, bukan hanya yang dibuat server ini.

## Deteksi socket

Endpoint dicoba berurutan pada setiap panggilan tool, dan yang pertama menjawab ping dipakai:

| Urutan | macOS dan Linux | Windows |
|---|---|---|
| 1 | `~/.kiri/run/docker.sock` | `npipe:////./pipe/kiri` |
| 2 | `/run/kiri/docker.sock` (daemon sebagai root) | |
| 3 | `DOCKER_HOST`, atau `/var/run/docker.sock` jika tidak diisi | `DOCKER_HOST`, atau `npipe:////./pipe/docker_engine` jika tidak diisi |

Jika Kiri mati tetapi engine lain (misalnya Docker Desktop) menjawab di urutan terakhir, perintah berjalan di engine itu. `DOCKER_HOST` mendukung `unix://`, `npipe://`, `tcp://`, dan `http://`, tanpa TLS atau SSH.

Jika tidak ada yang menjawab, tool mengembalikan error berisi daftar endpoint yang dicoba. Jalankan `kiri start` atau buka aplikasi Kiri, lalu ulangi; server MCP tidak perlu di-restart.

## Membersihkan sisa container

Sandbox dihapus setelah selesai, timeout, dibatalkan, atau saat server ditutup (sampai sekitar 5 detik setelah stdin ditutup). Jika proses server dimatikan paksa (SIGKILL, atau Task Manager di Windows), container yang sedang berjalan bisa tertinggal. Cari dengan:

```sh
docker --context kiri ps -a --filter label=kiri-mcp.session
```

## Struktur

```
src/
├── main.rs           start server, shutdown
├── server.rs         definisi tool MCP
├── connection.rs     deteksi endpoint Kiri
├── sandbox.rs        sandbox_exec
├── sandbox/tests.rs  test dengan daemon palsu
├── containers.rs     list, manage, logs
└── output.rs         pemotongan output
```

## Pengembangan

```sh
cargo test                # tanpa daemon
cargo test -- --ignored   # dengan Kiri yang sedang berjalan
```
