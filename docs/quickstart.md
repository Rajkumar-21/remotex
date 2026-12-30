# Quick Start

Run your first commands on a Linux host (SSH) and a Windows host (WinRM).

## Prerequisites

- remotex built (`cargo build --release`) or run via `cargo run`
- An SSH key for Linux targets (`~/.ssh/id_ed25519` by default)
- A password for Windows targets (WinRM)

## One Linux host — SSH, key-based

SSH is key-based only — the `ssh` binary cannot take a password on the command line.

```bash
./target/debug/remotex exec \
  --host linux01.example.com \
  --user root \
  --key-file ~/.ssh/id_ed25519 \
  --command "uptime"
```

Sample output:

```
RunResult: 1 ok, 0 failed
=== linux01.example.com (ssh) ===
exit_status: Some(0)
--- stdout ---
 09:14:22 up 10 days,  3:14,  1 user,  load average: 0.00, 0.01, 0.05
linux01.example.com
```

## One Windows host — WinRM

Default ports: 5985 for HTTP, 5986 for HTTPS.

```bash
./target/debug/remotex exec \
  --host win01.example.com \
  --port 5985 \
  --user Administrator \
  --password 'SuperSecret123!' \
  --transport winrm \
  --command "Get-Process | Select-Object -First 5"
```

## Across an inventory — mixed Linux + Windows

Create an inventory file (see [Inventory](inventory.md) for the full format):

```yaml
# inventory/hosts.yaml
hosts:
  - hostname: linux01.example.com
    port: 22
    username: root
    transport_kind: Ssh
    credential:
      kind: PrivateKey
      args:
        key_data: "ssh-ed25519 AAAA... "
        passphrase: null
    groups: [linux]
  - hostname: win01.example.com
    port: 5985
    username: Administrator
    transport_kind: Winrm
    credential:
      kind: Password
      args: SuperSecret123!
    groups: [windows]
```

Run against every host in a group:

```bash
./target/debug/remotex exec \
  --inventory inventory/hosts.yaml \
  --group linux \
  --command "uptime; hostname"
```

Leave `--group` off to run against every host in the inventory.

## File put — local → remote

```bash
./target/debug/remotex file put \
  --host linux01 \
  --user root \
  --key-file ~/.ssh/id_ed25519 \
  --source ./report.txt \
  --remote-path /tmp/report.txt
```

Put a file from Azure Blob Storage to a Windows host:

```bash
./target/debug/remotex file put \
  --host win01 \
  --user Administrator \
  --transport winrm \
  --password 'SuperSecret123!' \
  --source azblob://myaccount/mycontainer/report.txt?sig=... \
  --remote-path C:\temp\report.txt
```

## File fetch — remote → local

```bash
./target/debug/remotex file fetch \
  --host linux01 \
  --user root \
  --key-file ~/.ssh/id_ed25519 \
  --remote-path /tmp/out.log \
  --destination ./out.log
```

## Start the web UI

The web UI lets you manage inventory, credentials (encrypted at rest), scripts, and task runs through the browser.

```bash
export REMOTEX_MASTER_KEY=$(openssl rand -base64 32)
./target/debug/remotex server
```

Then open `http://127.0.0.1:3000/`.

`REMOTEX_MASTER_KEY` must decode to exactly 32 bytes. Generate one with `openssl rand -base64 32`.

See [Web Server & UI](server-ui.md) for the full UI reference.

## CLI quick reference

```bash
# Run a command on one host
remotex exec --host linux01 --user root --key-file ~/.ssh/id_ed25519 --command "df -h"

# Run a command on all hosts in an inventory group
remotex exec --inventory inventory/hosts.yaml --group web --command "uptime"

# Put a file from local or cloud store to a remote host
remotex file put --host linux01 --user root --key-file ~/.ssh/id_ed25519 \
  --source ./report.txt --remote-path /tmp/report.txt

# Fetch a file from a remote host
remotex file fetch --host linux01 --user root --key-file ~/.ssh/id_ed25519 \
  --remote-path /tmp/out.log --destination ./out.log

# Start the web UI server
REMOTEX_MASTER_KEY=$(openssl rand -base64 32) remotex server
```

## Next steps

- [Inventory](inventory.md) — define many hosts with groups
- [Transports](transports.md) — SSH and WinRM in depth
- [Secrets Management](secrets.md) — encrypted credentials
- [CLI Reference](cli-reference.md) — every flag explained
- [Examples](examples.md) — complete worked scenarios
