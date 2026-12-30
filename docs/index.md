# remotex

Agentless remote task runner for Linux and Windows — run commands on remote hosts from your terminal or a web UI, with **nothing installed on the target machines**.

| Capability | Linux / Unix | Windows |
|---|---|---|
| Connect | SSH (system `ssh`, key-based) | WinRM / WS-Management (HTTP 5985 / HTTPS 5986) |
| Run commands | ✅ | ✅ |
| Put files | SCP via system `scp` | WinRM streaming upload |
| Fetch files | SCP via system `scp` | WinRM streaming download |
| Cloud sources | Azure Blob, Azure File Share, AWS S3, presigned HTTPS | same |
| Built-in tasks | ping, disk, osinfo | ping, disk, osinfo |
| Target dependencies | none (sshd already present) | none (WinRM already present) |

## What remotex is

remotex is a small, dependency-free remote task runner you can drop into any project and reuse across teams. It runs commands on remote clients and reports per-host results — it is deliberately **not** a configuration-management playbook engine.

The control node drives everything; the target is passive (just an SSH daemon on Linux, or the built-in WinRM listener on Windows).

```
remotex exec --host linux01 --user root --key-file ~/.ssh/id_ed25519 --command "uptime"
remotex exec --host win01 --user Administrator --transport winrm --password '...' --command "Get-ComputerInfo"
remotex server                          # web UI: inventory, encrypted credentials, scripts, tasks
```

## Why agentless

- **Nothing to install on targets** — no agent, no Python, no runtime, no runtime dependencies.
- **Standard protocols only** — SSH on Linux/Unix, WinRM (WS-Management) on Windows. Both come pre-installed on virtually every host.
- **No open extra ports** beyond what the OS already listens on.
- **No side effects** — remotex never copies itself to the target and never leaves a resident process behind.

## Secrets management — no hard-coded VM credentials

remotex never writes plaintext passwords or private keys to inventory YAML or disk. Credentials are supplied in one of three ways — the same envelope encryption pattern as Kubernetes Secrets or HashiCorp Vault:

1. **Runtime CLI flags** (ad-hoc, nothing stored)
2. **Encrypted database via web UI** (AES-256-GCM, `REMOTEX_MASTER_KEY`)
3. **External secret store** (Vault / K8s Secrets pattern)

See [Secrets Management](secrets.md) for details.

## Quick navigation

- [Installation](installation.md) — build and run remotex
- [Quick Start](quickstart.md) — your first SSH and WinRM commands
- [Inventory](inventory.md) — YAML inventory with groups
- [Transports](transports.md) — SSH and WinRM details
- [Secrets Management](secrets.md) — credentials and encryption
- [CLI Reference](cli-reference.md) — every command and flag
- [Web Server & UI](server-ui.md) — browser-based management
- [Cloud Storage](cloud-storage.md) — azblob, azfiles, s3, https
- [Built-in Tasks](tasks.md) — ping, disk, osinfo
- [Examples](examples.md) — full worked examples
- [Library Reference](library.md) — use remotex as a Rust library
