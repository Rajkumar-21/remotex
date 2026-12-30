# Introduction

remotex is an **agentless remote task runner** for Linux and Windows. You run commands, put files, and fetch files on remote hosts from a single control node — over SSH (Linux/Unix) and WinRM/WS-Management (Windows) — without installing any agent, Python, or runtime on the targets.

## Core design principles

### 1. Agentless

The target machine runs **nothing special**. On Linux/Unix, remotex uses the system `ssh` and `scp` clients. On Windows, it uses the built-in WinRM listener (WS-Management over HTTP/HTTPS). No agent binary, no Python interpreter, no runtime is copied to or executed on the target beyond what the OS already ships.

### 2. Control node drives everything

remotex initiates every connection, runs every command, and transfers every file from the control node. The target is passive — it only responds to the standard SSH or WinRM protocol it already speaks.

### 3. One transport trait, interchangeable backends

Internally remotex is built around a [`Transport`](https://docs.rs/remotex/latest/remotex/transport/trait.Transport.html) trait with four operations:

- `connect` — establish and authenticate a session
- `exec_command` — run a command and capture stdout/stderr/exit code
- `put_file` — upload a file from local or cloud storage
- `fetch_file` — download a file to local or cloud storage

Two implementations exist:

| Transport | Target | Protocol | Default port |
|---|---|---|---|
| `SshTransport` | Linux / Unix | SSH (`ssh`/`scp` binaries) | 22 |
| `WinrmTransport` | Windows | WinRM / WS-Management | 5985 (HTTP) / 5986 (HTTPS) |

Because each host carries its own `TransportKind`, you can mix SSH and WinRM hosts in the same inventory and run against them in parallel.

### 4. Concurrent execution

`executor::run_command` runs one command across many hosts with a bounded semaphore (default concurrency: 10). Each host gets its own transport instance, so a mixed fleet of Linux and Windows machines runs in parallel, and results are collected per-host.

### 5. Secrets never touch disk

Passwords and private keys are never written to inventory YAML or to disk in plaintext. They are supplied either at runtime via CLI flags, or stored encrypted at rest (AES-256-GCM) in a SQLite database through the web UI, protected by `REMOTEX_MASTER_KEY`. Plaintext is decrypted in memory at run time and discarded after the session closes.

## Architecture

```mermaid
flowchart TD
    A[Control Node] -->|exec_command| B[Transport Trait]
    B --> C[SSH Transport]
    B --> D[WinRM Transport]
    C -->|system ssh/scp| E[Linux target - sshd]
    D -->|WinRM WS-Man| F[Windows target - WinRM]
    G[Inventory YAML] --> H[Executor]
    H -->|bounded concurrency| B
    I[Web UI / Axum] --> J[(SQLite + AES-256-GCM)]
    I --> H
```

## Feature summary

| Area | Details |
|---|---|
| **Command execution** | Run any command on one host or across an inventory group, with per-host stdout/stderr/exit code |
| **File put** | Upload a local file, or an object from Azure Blob, Azure File Share, AWS S3, or an HTTPS URL |
| **File fetch** | Download a remote file to a local path, or push it up to a cloud store |
| **Inventory** | YAML file with hosts, ports, credentials, groups |
| **Transports** | SSH (key-based) and WinRM (password) |
| **Concurrency** | Semaphore-bounded parallel runs across hosts |
| **Secrets** | AES-256-GCM field-level encryption, `REMOTEX_MASTER_KEY` |
| **Web UI** | Axum backend + embedded SPA for hosts, credentials, scripts, tasks |
| **Cloud storage** | azblob://, azfiles://, s3://, https:// (presigned) |
| **Built-in tasks** | ping, disk, osinfo (via the web UI) |
| **Library** | Rust crate you can `use remotex::{...}` in your own projects |

## Get started

1. [Installation](installation.md) — build remotex
2. [Quick Start](quickstart.md) — run your first command
3. [Inventory](inventory.md) — manage many hosts
4. [CLI Reference](cli-reference.md) — full flag reference
