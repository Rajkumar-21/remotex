# remotex

Agentless remote task runner for Linux and Windows — run commands on remote hosts
from your terminal or a web UI. **Nothing is installed on the target machines.**
No agent, no Python, no runtime, nothing copied to the host. The control node
drives everything; the target is passive (just an SSH daemon on Linux, or the
built-in WinRM listener on Windows).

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

## Installation

You can install remotex in three ways: from GitHub Releases (recommended), from
source, or as a Rust library dependency.

### Option 1 — Install from GitHub Releases (Linux / macOS)

```bash
curl -sSfL https://raw.githubusercontent.com/Rajkumar-21/remotex/main/install.sh | sh
```

Install a specific version:

```bash
curl -sSfL https://raw.githubusercontent.com/Rajkumar-21/remotex/main/install.sh | sh -s -- --version v0.1.0
```

Upgrade to the latest:

```bash
curl -sSfL https://raw.githubusercontent.com/Rajkumar-21/remotex/main/install.sh | sh -s -- --upgrade
```

Uninstall:

```bash
curl -sSfL https://raw.githubusercontent.com/Rajkumar-21/remotex/main/install.sh | sh -s -- --uninstall
```

The script installs to `/usr/local/bin` (or `~/.local/bin` as a fallback).

### Option 2 — Install from GitHub Releases (Windows, PowerShell)

```powershell
irm https://raw.githubusercontent.com/Rajkumar-21/remotex/main/install.ps1 | iex
```

Install a specific version:

```powershell
irm https://raw.githubusercontent.com/Rajkumar-21/remotex/main/install.ps1 | iex -- -Version v0.1.0
```

Upgrade:

```powershell
irm https://raw.githubusercontent.com/Rajkumar-21/remotex/main/install.ps1 | iex -- -Upgrade
```

Uninstall:

```powershell
irm https://raw.githubusercontent.com/Rajkumar-21/remotex/main/install.ps1 | iex -- -Uninstall
```

The script installs to `%ProgramFiles%\remotex` (or `%LOCALAPPDATA%\remotex` as
a fallback).

### Option 3 — Build from source

Requires the Rust toolchain ([rustup](https://rustup.rs/)):

```bash
git clone https://github.com/Rajkumar-21/remotex.git
cd remotex
cargo build --release
./target/release/remotex --help
```

### Supported targets

| Target | Asset |
|---|---|
| Linux x86_64 (static, musl) | `remotex-x86_64-unknown-linux-musl` |
| macOS x86_64 (Intel) | `remotex-x86_64-apple-darwin` |
| macOS aarch64 (Apple Silicon) | `remotex-aarch64-apple-darwin` |
| Windows x86_64 | `remotex-x86_64-pc-windows-msvc.exe` |

Binaries are built and attached to GitHub Releases on every `v*` tag by
`.github/workflows/release.yml`.

## Quick start

### One Linux host (SSH, key-based auth)

SSH is key-based only — the `ssh` binary cannot take a password on the command
line.

```bash
remotex exec \
  --host linux01.example.com \
  --user root \
  --key-file ~/.ssh/id_ed25519 \
  --command "uptime"
```

### One Windows host (WinRM)

Default ports: 5985 for HTTP, 5986 for HTTPS.

```bash
remotex exec \
  --host win01.example.com \
  --port 5985 \
  --user Administrator \
  --password 'SecretPassword' \
  --transport winrm \
  --command "Get-Process | Select-Object -First 5"
```

### Across an inventory (mixed Linux + Windows)

```bash
remotex exec \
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
export REMOTEX_MASTER_KEY=$(openssl rand -base64 32)
remotex server
```

Then open `http://127.0.0.1:3000/`. The UI lets you manage inventory, stored
credentials (encrypted at rest), uploaded scripts, and task runs.

## CLI reference

```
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

## Secrets management — no hard-coded VM credentials

remotex never writes plaintext passwords or private keys to inventory YAML or
disk. Credentials are supplied in one of three ways — the same envelope
encryption pattern as Kubernetes Secrets or HashiCorp Vault:

### Method 1 — Runtime CLI flags (ad-hoc, nothing stored)

Pass credentials directly on the command line. Nothing is persisted.

### Method 2 — Encrypted database via web UI

Store hosts and credentials in SQLite. Credential payloads are encrypted at
rest with **AES-256-GCM** using `REMOTEX_MASTER_KEY`. Only the ID and name of
a credential are ever exposed; plaintext is decrypted in memory at run time
and discarded after the session closes.

### Method 3 — External secret store (Vault / K8s Secrets pattern)

The same model integrates with external secret stores: the control node holds
`REMOTEX_MASTER_KEY` (your root key), the database holds ciphertext (like a
Kubernetes Secret object), and plaintext is fetched only at run time.

See [Secrets Management](https://Rajkumar-21.github.io/remotex/secrets/) for details.

## Security

remotex is designed to be secure by default. The following protections are
enabled unless you explicitly opt out:

### Wire encryption

- **SSH (Linux/macOS/Unix targets):** The system `ssh` client encrypts the
  session. Host keys are verified against a `known_hosts` file
  (`~/.ssh/remotex_known_hosts` by default) using strict host-key checking.
  Unknown hosts are rejected unless you pass `--ssh-no-strict-host-key`.
- **WinRM (Windows targets):** HTTPS (port 5986) is required by default.
  Plaintext HTTP (5985) is refused unless you pass `--winrm-allow-http`.
  Server certificates are validated against a trusted CA; self-signed certs
  are rejected unless you pass `--winrm-accept-invalid-certs` (or supply a CA
  bundle with `--winrm-ca-cert`). Authentication defaults to Negotiate
  (Kerberos-preferred) with encryption required.

### Control-node security

- **Web UI/API:** The server listens on `127.0.0.1:3000` by default. Set
  `REMOTEX_ADMIN_TOKEN` (or `--admin-token`) to require a bearer token on every
  API request. Without a token the API is unauthenticated — only bind to
  localhost.
- **Credentials at rest:** Stored credentials are encrypted with AES-256-GCM
  (random nonce per value), bound to their database row so ciphertext cannot be
  swapped between rows.
- **Secrets in memory:** Credentials are zeroized after use.
- **Script temp files:** Scripts written to targets use unpredictable per-run
  paths to avoid temp-file races.

### CLI security flags

| Flag | Transport | Default | Purpose |
|------|-----------|---------|---------|
| `--ssh-known-hosts PATH` | SSH | `~/.ssh/remotex_known_hosts` | known_hosts file for host-key verification |
| `--ssh-no-strict-host-key` | SSH | off | Accept any host key (insecure; lab only) |
| `--winrm-allow-http` | WinRM | off | Allow plaintext HTTP (5985) (insecure) |
| `--winrm-accept-invalid-certs` | WinRM | off | Accept self-signed/invalid server certs (insecure) |
| `--winrm-ca-cert PATH` | WinRM | none | CA bundle for verifying the server certificate |
| `--winrm-auth-method` | WinRM | `negotiate` | `negotiate`, `ntlm`, or `basic` |
| `--winrm-encryption` | WinRM | `request` | `request` (require encryption) or `never` |
| `--admin-token TOKEN` | Server | none | Bearer token required on every API request |

See [Security](https://Rajkumar-21.github.io/remotex/security/) for the full
security review, threat model, and hardening checklist.

## As a library (for use in other projects)

```toml
# Cargo.toml
remotex = { git = "https://github.com/Rajkumar-21/remotex.git" }
```

```rust
use remotex::{executor, inventory::Host, transport::{Credential, TransportKind}};

let key_data = std::fs::read_to_string("~/.ssh/id_ed25519").unwrap();

let hosts = vec![Host {
    hostname: "linux01.example.com".into(),
    port: 22,
    username: "root".into(),
    transport_kind: TransportKind::Ssh,
    credential: Some(Credential::PrivateKey { key_data, passphrase: None }),
    groups: vec!["linux".into()],
}];

let result = executor::run_command(&hosts, "uptime", 10).await?;
for (hostname, r) in &result.hosts {
    println!("{hostname}: ok={} stdout={:?}", r.success, r.stdout);
}
```

## Documentation

Full documentation is hosted on GitHub Pages (built with [MkDocs](https://www.mkdocs.org/)):

👉 https://Rajkumar-21.github.io/remotex/

The documentation covers installation, quick start, inventory, transports (SSH & WinRM), secrets management, CLI reference, the web UI, cloud storage, built-in tasks, examples, library reference, and FAQ/troubleshooting.

## License

MIT