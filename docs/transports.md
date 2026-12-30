# Transports (SSH & WinRM)

remotex is built around a [`Transport`](https://docs.rs/remotex/latest/remotex/transport/trait.Transport.html) trait. Every connection backend implements four operations:

- `connect` — establish and authenticate a session
- `exec_command` — run a command and capture stdout/stderr/exit code
- `put_file` — upload a file from local or cloud storage
- `fetch_file` — download a file to local or cloud storage
- `close` — tear down the session

Two transports ship with remotex: **SSH** for Linux/Unix and **WinRM** for Windows.

## SSH transport (Linux / Unix)

The control node wraps the system `ssh` and `scp` clients via `tokio::process`. The target runs only a standard SSH daemon — already present on virtually all Linux/Unix hosts.

| Detail | Value |
|---|---|
| Protocol | SSH |
| Default port | 22 |
| Authentication | Private key only (key-based) |
| Binary used | `ssh` / `scp` |
| Passphrase keys | Not yet supported — use an unencrypted key |

### How it works

- The private key is written to a temporary file and passed via `ssh -i`.
- `BatchMode=yes`, `StrictHostKeyChecking=accept-new`, and `UserKnownHostsFile=/dev/null` are set for unattended operation.
- Commands run over a single `ssh` invocation; files transfer over `scp`.
- No `libssh2`, no C dependencies, nothing installed on the target.

### Example

```bash
remotex exec --host linux01 --user root \
  --key-file ~/.ssh/id_ed25519 \
  --command "uptime; hostname"
```

### Password auth over SSH

The `ssh` binary cannot take a password on the command line, so remotex returns a clear auth error if you try to use `Password` with the SSH transport. Use key-based auth (`PrivateKey`) or install `sshpass`.

## WinRM transport (Windows)

Uses [`winrm-rs`](https://docs.rs/winrm-rs) — an async WinRM/WS-Management client. Windows targets run WinRM out of the box; PowerShell is the default shell.

| Detail | Value |
|---|---|
| Protocol | WinRM / WS-Management |
| Default port | 5985 (HTTP) / 5986 (HTTPS) |
| Authentication | Password (NTLMv2) |
| Shell | PowerShell |
| Client | `winrm-rs` |

### How it works

- `Credential::Password` maps to WinRM password auth (NTLM over HTTP/HTTPS).
- `Credential::PrivateKey` is rejected — WinRM does not use SSH keys.
- `accept_invalid_certs = true` allows self-signed/internal-CA listeners in lab environments (pin or trust the CA in production).
- Commands run via `run_powershell`; files upload/download via WinRM streaming.

### Example

```bash
remotex exec --host win01 --user Administrator \
  --transport winrm --password 'SuperSecret123!' \
  --command "Get-ComputerInfo"
```

To use HTTPS, set `--port 5986`.

## Connection timeouts

`ConnectionConfig` carries two timeouts:

| Field | Default | Meaning |
|---|---|---|
| `connect_timeout_secs` | 30 | Seconds before a connection attempt times out |
| `command_timeout_secs` | 300 | Seconds before a command times out |

These are set per-host in the inventory or derived from defaults.

## Mixed fleets

Each host carries its own `TransportKind`, so SSH and WinRM hosts can be mixed in the same inventory and run in parallel:

```yaml
hosts:
  - hostname: linux01
    transport_kind: Ssh
    groups: [linux]
  - hostname: win01
    transport_kind: Winrm
    groups: [windows]
```

```bash
remotex exec --inventory hosts.yaml --command "uptime"
# runs on both hosts in parallel, each with its own transport
```

## Transport errors

All transport-level errors are [`TransportError`](https://docs.rs/remotex/latest/remotex/transport/enum.TransportError.html):

| Variant | Meaning |
|---|---|
| `Connect` | Connection / session setup failed |
| `Auth` | Authentication failed (bad key, bad password, unsupported auth) |
| `Exec` | Command execution failed |
| `Transfer` | File transfer failed |
| `Closed` | Session was closed |
| `Io` | Underlying I/O error |
| `Other` | Other transport error |

## Next steps

- [Inventory](inventory.md) — define hosts with their transport kind
- [Secrets Management](secrets.md) — credentials without plaintext on disk
- [CLI Reference](cli-reference.md) --transport, --port, --key-file, --password
