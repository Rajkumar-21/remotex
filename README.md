# remotex

Agentless remote task runner for Linux and Windows — from your terminal or a
web UI. **Nothing is installed on the target machines.** No agent, no Python,
no runtime, nothing copied to the host. The control node drives everything;
the target is passive (just an SSH daemon on Linux, or the built-in WinRM
listener on Windows).

```
remotex exec --host linux01 --user root --key-file ~/.ssh/id_ed25519 --command "uptime"
remotex exec --host win01 --user Administrator --transport winrm --password '...' --command "Get-ComputerInfo"
remotex server                          # web UI: inventory, encrypted credentials, scripts, tasks
```

## What remotex is

A small, dependency-free remote task runner you can drop into any project and
reuse across teams. It runs commands on remote clients and reports per-host
results — it is deliberately **not** a configuration-management playbook
engine.

| Capability | Linux / Unix | Windows |
|---|---|---|
| Connect | SSH (system `ssh`, key-based) | WinRM / WS-Management (HTTP 5985 / HTTPS 5986) |
| Run commands | ✅ | ✅ |
| Put files | SCP via system `scp` | WinRM streaming upload |
| Fetch files | SCP via system `scp` | WinRM streaming download |
| Cloud sources | Azure Blob, Azure File Share, AWS S3, presigned HTTPS | same |
| Built-in tasks | ping, disk, osinfo | ping, disk, osinfo |
| Target dependencies | none (sshd already present) | none (WinRM already present) |

## Secrets management — no hard-coded VM credentials

remotex never writes plaintext passwords or private keys to inventory YAML or
disk. Credentials are supplied in one of three ways — the same envelope
encryption pattern as Kubernetes Secrets or HashiCorp Vault:

### Method 1 — Runtime CLI flags (ad-hoc, nothing stored)

```bash
# SSH host, key-based (no password on target)
remotex exec --host linux01 --user root --key-file ~/.ssh/id_ed25519 --command "uptime"

# Windows host over WinRM, password passed at runtime
remotex exec --host win01 --user Administrator --transport winrm --password 'SuperSecret123!' --command "Get-ComputerInfo"
```

### Method 2 — Encrypted database via web UI

Store hosts and credentials in SQLite. Credential payloads are encrypted at
rest with **AES-256-GCM** using `REMOTEX_MASTER_KEY`. Only the ID and name of
a credential are ever exposed; plaintext is decrypted in memory at run time
and discarded after the session closes.

```bash
export REMOTEX_MASTER_KEY=$(openssl rand -base64 32)
cargo run -- server
```

Open `http://127.0.0.1:3000/` to add hosts, credentials, scripts, and run
tasks through the browser.

### Method 3 — External secret store (Vault / K8s Secrets pattern)

The same model integrates with external secret stores: the control node holds
`REMOTEX_MASTER_KEY` (your root key), the database holds ciphertext (like a
Kubernetes Secret object), and plaintext is fetched only at run time. To plug
in Vault, replace `Crypto::from_env()` in `src/main.rs` with a Vault lookup.

`REMOTEX_MASTER_KEY` must decode to exactly 32 bytes. Generate one with
`openssl rand -base64 32`.

## Quick start

```bash
cargo build
./target/debug/remotex --help
./target/debug/remotex exec --help
```

### One Linux host (SSH, key-based auth)

```bash
./target/debug/remotex exec \
  --host linux01.example.com \
  --user root \
  --key-file ~/.ssh/id_ed25519 \
  --command "uptime"
```

SSH is key-based only — the `ssh` binary cannot take a password on the command
line.

### One Windows host (WinRM)

```bash
./target/debug/remotex exec \
  --host win01.example.com \
  --port 5985 \
  --user Administrator \
  --password 'SecretPassword' \
  --transport winrm \
  --command "Get-Process | Select-Object -First 5"
```

Default ports: 22 for `ssh`, 5985 for `winrm` (use 5986 for HTTPS).

### Across an inventory (mixed Linux + Windows)

```bash
./target/debug/remotex exec \
  --inventory examples/inventory/hosts.example.yaml \
  --group linux \
  --command "uptime"
```

Leave `--group` off to run against every host in the inventory.

### File put / fetch

```bash
# Local file → remote host
remotex file put --host linux01 --user root --key-file ~/.ssh/id_ed25519 \
  --source ./report.txt --remote-path /tmp/report.txt

# Remote host → local file
remotex file fetch --host linux01 --user root --key-file ~/.ssh/id_ed25519 \
  --remote-path /tmp/out.log --destination ./out.log

# Cloud store → remote host (Azure Blob example)
remotex file put --host win01 --user Administrator --transport winrm \
  --password '...' \
  --source azblob://myaccount/mycontainer/report.txt?sig=... \
  --remote-path C:\temp\report.txt
```

Supported source/destination URIs: local path, `azblob://`, `azfiles://`,
`s3://`, `https://` (presigned URL).

### Built-in tasks (web UI)

| Task | SSH (Linux) | WinRM (Windows) |
|---|---|---|
| ping | `uptime; hostname` | `Get-Date; $env:COMPUTERNAME` |
| disk | `df -h` | `Get-Volume` (usage %) |
| osinfo | `uname -a; /etc/os-release` | `Get-ComputerInfo` |

### Start the web UI

```bash
REMOTEX_MASTER_KEY=$(openssl rand -base64 32) cargo run -- server
```

Then open `http://127.0.0.1:3000/`. The UI lets you manage inventory, stored
credentials (encrypted at rest), uploaded scripts, and task runs.

## CLI reference

```text
remotex exec --host <host> --user <user> --key-file <key> --command <cmd>
remotex exec --host <host> --user <user> --password <pw> --transport winrm --command <cmd>
remotex exec --inventory <file.yaml> [--group <group>] --command <cmd>
remotex file put --host <host> --source <path-or-uri> --remote-path <path>
remotex file fetch --host <host> --remote-path <path> --destination <path-or-uri>
remotex server --bind 127.0.0.1:3000 --database remotex.db
```

| Option | Meaning |
|---|---|
| `--host` | Single target hostname (exclusive with `--inventory`) |
| `--port` | Override port (22 ssh / 5985 winrm by default) |
| `--user` | Remote username |
| `--password` | Password (required for `winrm`) |
| `--key-file` | SSH private key path (required for `ssh`) |
| `--transport` | `ssh` or `winrm` (default `ssh`) |
| `--inventory` | YAML inventory file (exclusive with `--host`) |
| `--group` | Run only hosts in this inventory group |
| `--command` | Command to execute on each target |
| `--concurrency` | Max concurrent connections (default 10) |
| `--source` | File source: local path or `azblob://`/`azfiles://`/`s3://`/`https://` |
| `--remote-path` | Destination path on the remote host |
| `--destination` | File destination: local path or cloud-store URI |

### Server options

| Option | Meaning |
|---|---|
| `--bind` | HTTP listen address (default `127.0.0.1:3000`) |
| `--database` | SQLite database path (default `remotex.db`) |
| `--scripts-dir` | Directory for uploaded scripts (default `scripts`) |

Requires `REMOTEX_MASTER_KEY` environment variable for credential encryption.

## As a library (for use in other projects)

```rust
use remotex::{executor, inventory::Host, transport::{Credential, TransportKind}};

let key_data = std::fs::read_to_string("~/.ssh/id_ed25519").unwrap();

let hosts = vec![Host {
    hostname: "linux01.example.com".into(),
    port: 22,
    username: "root".into(),
    credential: Some(Credential::PrivateKey { key_data, passphrase: None }),
    groups: vec!["linux".into()],
}];

let result = executor::run_command(&hosts, "uptime", 10).await?;
for (hostname, r) in &result.hosts {
    println!("{hostname}: ok={} stdout={:?}", r.success, r.stdout);
}
```

## How it works

- `Transport` trait — `connect`, `exec_command`, `put_file`, `fetch_file`,
  `close`. One trait, interchangeable backends.
- SSH transport (`src/ssh.rs`) — wraps the system `ssh`/`scp` clients via
  `tokio::process`. Private keys go to a temp file with `-i`. No `libssh2`,
  no C dependencies.
- WinRM transport (`src/winrm.rs`) — `winrm-rs` async client over HTTP/HTTPS
  (5985/5986), running PowerShell on the Windows target (already shipped).
- `executor::run_command` — one command across an inventory, bounded semaphore
  concurrency, per-host `HostResult`s. Each host uses its own transport kind
  (SSH or WinRM), so mixed fleets run in parallel.
- `inventory::Inventory` — hosts + groups, loadable from YAML.
- `crypto::Crypto` — AES-256-GCM field-level encryption for credentials at rest.
- `server` module — Axum HTTP backend + embedded SPA UI for hosts, credentials,
  scripts, and task runs.

No target dependencies: nothing is installed, copied, or run on the target
beyond what the OS already ships (sshd / PowerShell + WinRM).

## Documentation

Full documentation is hosted on GitHub Pages (built with [MkDocs](https://www.mkdocs.org/)):

👉 https://Rajkumar-21.github.io/remotex/

The documentation covers installation, quick start, inventory, transports (SSH & WinRM), secrets management, CLI reference, the web UI, cloud storage, built-in tasks, examples, and the library reference.

## License

MIT