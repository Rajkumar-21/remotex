# CLI Reference

```
remotex <command> [options]
```

## Global

| Option | Meaning |
|---|---|
| `--help` | Show help |
| `--version` | Show version |

## Subcommands

### `remotex exec`

Execute a command on one or more remote hosts.

```
remotex exec --host <host> [--port <port>] --user <user>
             [--password <pw>] [--key-file <key>]
             [--transport ssh|winrm] [--inventory <file>]
             [--group <group>] --command <cmd>
             [--concurrency <n>]
```

| Flag | Meaning | Required? |
|---|---|---|
| `--host` | Single target hostname (exclusive with `--inventory`) | one of host/inventory |
| `--port` | Override port (22 ssh / 5985 winrm default) | no |
| `--user` | Remote username | yes |
| `--password` | Password (required for winrm; ssh cannot take a password on CLI) | no |
| `--key-file` | SSH private key path (required for ssh) | no |
| `--transport` | `ssh` or `winrm` (default `ssh`) | no |
| `--inventory` | YAML inventory file (exclusive with `--host`) | one of host/inventory |
| `--group` | Run only hosts in this inventory group | no |
| `--command` | Command to execute on each target | yes |
| `--concurrency` | Max concurrent connections (default 10) | no |

**Examples**

```bash
# One Linux host (SSH, key-based)
remotex exec --host linux01 --user root \
  --key-file ~/.ssh/id_ed25519 --command "uptime"

# One Windows host (WinRM)
remotex exec --host win01 --user Administrator \
  --transport winrm --password 'SuperSecret123!' \
  --command "Get-ComputerInfo"

# Across an inventory group
remotex exec --inventory inventory/hosts.yaml --group linux \
  --command "uptime; hostname"

# All hosts in inventory
remotex exec --inventory inventory/hosts.yaml --command "uptime"
```

### `remotex file put`

Copy a file from a local path or cloud store to a remote host.

```
remotex file put --host <host> [--port <port>] --user <user>
                 [--password <pw>] [--key-file <key>]
                 [--transport ssh|winrm] --source <source>
                 --remote-path <path>
```

| Flag | Meaning | Required? |
|---|---|---|
| `--host` | Target hostname | yes |
| `--port` | Override port (22 ssh / 5985 winrm default) | no |
| `--user` | Remote username | yes |
| `--password` | Password (required for winrm) | no |
| `--key-file` | SSH private key path (required for ssh) | no |
| `--transport` | `ssh` or `winrm` (default `ssh`) | no |
| `--source` | Source: local path or `azblob://`/`azfiles://`/`s3://`/`https://` | yes |
| `--remote-path` | Destination path on the remote host | yes |

**Supported source URIs**

```
azblob://<account>/<container>/<blob>[?sas=...]
azfiles://<account>/<share>/<path>[?sas=...]
s3://<bucket>/<key>[?region=<r>][&presigned=<url>]
https://<presigned-url>
```

**Examples**

```bash
# Local file → Linux host
remotex file put --host linux01 --user root --key-file ~/.ssh/id_ed25519 \
  --source ./report.txt --remote-path /tmp/report.txt

# Azure Blob → Windows host
remotex file put --host win01 --user Administrator --transport winrm \
  --password '...' \
  --source azblob://myaccount/mycontainer/report.txt?sig=... \
  --remote-path C:\temp\report.txt
```

### `remotex file fetch`

Copy a file from a remote host to a local path or cloud store.

```
remotex file fetch --host <host> [--port <port>] --user <user>
                   [--password <pw>] [--key-file <key>]
                   [--transport ssh|winrm] --remote-path <path>
                   --destination <dest>
```

| Flag | Meaning | Required? |
|---|---|---|
| `--host` | Target hostname | yes |
| `--port` | Override port | no |
| `--user` | Remote username | yes |
| `--password` | Password (required for winrm) | no |
| `--key-file` | SSH private key path (required for ssh) | no |
| `--transport` | `ssh` or `winrm` (default `ssh`) | no |
| `--remote-path` | Path on the remote host to fetch | yes |
| `--destination` | Destination: local path or cloud-store URI | yes |

**Example**

```bash
remotex file fetch --host linux01 --user root \
  --key-file ~/.ssh/id_ed25519 \
  --remote-path /tmp/out.log --destination ./out.log
```

### `remotex server`

Start the web backend + UI for managing inventory, credentials, scripts, and tasks. Requires `REMOTEX_MASTER_KEY`.

```
remotex server [--bind <addr>] [--database <path>] [--scripts-dir <dir>]
```

| Flag | Meaning | Default |
|---|---|---|
| `--bind` | HTTP listen address | `127.0.0.1:3000` |
| `--database` | SQLite database path | `remotex.db` |
| `--scripts-dir` | Directory for uploaded scripts | `scripts` |

**Example**

```bash
export REMOTEX_MASTER_KEY=$(openssl rand -base64 32)
remotex server --bind 127.0.0.1:3000 --database remotex.db
```

Then open `http://127.0.0.1:3000/`.

## Connection defaults

| Transport | Default port | Auth |
|---|---|---|
| `ssh` | 22 | Private key (`--key-file`) |
| `winrm` | 5985 | Password (`--password`) |

Use `--port 5986` for WinRM over HTTPS.

## Output format

`remotex exec` prints an aggregated `RunResult`:

```
RunResult: 2 ok, 1 failed
=== linux01 (ssh) ===
exit_status: Some(0)
--- stdout ---
09:14:22 up 10 days
=== win01 (winrm) ===
ERROR: authentication failed: ...
```

Each host shows its transport, exit status, stdout, stderr, or error.

## Next steps

- [Inventory](inventory.md) — YAML inventory format
- [Transports](transports.md) — SSH and WinRM details
- [Secrets Management](secrets.md) — credentials without plaintext
- [Web Server & UI](server-ui.md) — browser-based management
