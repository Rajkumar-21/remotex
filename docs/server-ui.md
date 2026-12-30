# Web Server & UI

remotex includes an **Axum HTTP backend with an embedded SPA** for managing inventory, credentials (encrypted at rest), uploaded scripts, and task runs — all from your browser.

## Start the server

```bash
export REMOTEX_MASTER_KEY=$(openssl rand -base64 32)
cargo run -- server
```

Then open `http://127.0.0.1:3000/`.

### Server flags

| Flag | Meaning | Default |
|---|---|---|
| `--bind` | HTTP listen address | `127.0.0.1:3000` |
| `--database` | SQLite database path | `remotex.db` |
| `--scripts-dir` | Directory for uploaded scripts | `scripts` |

`REMOTEX_MASTER_KEY` is required — it encrypts credentials at rest with AES-256-GCM. Generate one with `openssl rand -base64 32`.

## What the UI does

| Section | What you manage |
|---|---|
| **Inventory** | Add, edit, delete hosts; assign them to groups |
| **Credentials** | Store passwords/keys encrypted at rest; only ID + name exposed |
| **Scripts** | Upload scripts to run as built-in or ad-hoc tasks |
| **Tasks** | Run built-in tasks (ping, disk, osinfo) or custom scripts across hosts |
| **Task runs** | View per-host results: exit status, stdout, stderr, errors |

## Built-in tasks

Available through the UI (Tasks → Run a task):

| Task | SSH (Linux) command | WinRM (Windows) command |
|---|---|---|
| `ping` | `uptime; hostname` | `Get-Date; $env:COMPUTERNAME` |
| `disk` | `df -h` | `Get-Volume` (usage %) |
| `osinfo` | `uname -a; /etc/os-release` | `Get-ComputerInfo` |

## Encrypted credentials

Credential payloads are stored in SQLite encrypted with **AES-256-GCM** using `REMOTEX_MASTER_KEY`. Only the ID and name of a credential are ever exposed in the UI; plaintext is decrypted in memory at run time and discarded after the session closes.

This is the same envelope pattern as [Secrets Management](secrets.md).

## API

The server exposes JSON endpoints consumed by the embedded SPA:

| Endpoint | Method | Purpose |
|---|---|---|
| `/api/hosts` | GET/POST | List or create hosts |
| `/api/hosts/{id}` | GET/PUT/DELETE | Read, update, or delete a host |
| `/api/credentials` | GET/POST | List or create credentials (metadata only) |
| `/api/scripts` | GET/POST | List or upload scripts |
| `/api/tasks` | POST | Run a task across hosts |
| `/api/task-runs` | GET | List task run results |

## Security notes

- Bind to `127.0.0.1` (default) for local-only access. Use a reverse proxy with TLS if exposing remotely.
- `REMOTEX_MASTER_KEY` protects all stored credentials — rotate it if compromised.
- The database file (`remotex.db`) contains only ciphertext for credentials; never store the master key next to it in plaintext.

## Next steps

- [CLI Reference](cli-reference.md) — `remotex server` flags
- [Secrets Management](secrets.md) — how encryption works
- [Tasks](tasks.md) — built-in and custom tasks
- [Library Reference](library.md) — server internals (`AppState`, `db`, `handlers`)
