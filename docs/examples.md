# Examples

Complete, copy-pasteable scenarios showing remotex in action.

## Example 1 — One Linux host (SSH, key-based)

```bash
remotex exec --host linux01.example.com \
  --user root \
  --key-file ~/.ssh/id_ed25519 \
  --command "uptime; df -h; hostname"
```

## Example 2 — One Windows host (WinRM)

```bash
remotex exec --host win01.example.com \
  --port 5985 \
  --user Administrator \
  --password 'SuperSecret123!' \
  --transport winrm \
  --command "Get-ComputerInfo | Select-Object CsName, OsVersion"
```

Use `--port 5986` for WinRM over HTTPS.

## Example 3 — Mixed fleet across an inventory

**`inventory/hosts.yaml`**

```yaml
hosts:
  - hostname: linux01.example.com
    port: 22
    username: root
    transport_kind: Ssh
    credential:
      kind: PrivateKey
      args:
        key_data: "PLACE_YOUR_SSH_KEY_HERE"
        passphrase: null
    groups: [linux, web]
  - hostname: linux02.example.com
    port: 22
    username: root
    transport_kind: Ssh
    credential:
      kind: PrivateKey
      args:
        key_data: "PLACE_YOUR_SSH_KEY_HERE"
        passphrase: null
    groups: [linux, db]
  - hostname: win01.example.com
    port: 5985
    username: Administrator
    transport_kind: Winrm
    credential:
      kind: Password
      args: PLACE_YOUR_WINDOWS_PASSWORD_HERE
    groups: [windows]
```

**Run on all Linux hosts**

```bash
remotex exec --inventory inventory/hosts.yaml --group linux \
  --command "uptime; hostname"
```

**Run on all hosts**

```bash
remotex exec --inventory inventory/hosts.yaml --command "uptime"
```

## Example 4 — Put a file from local disk

```bash
remotex file put --host linux01 --user root \
  --key-file ~/.ssh/id_ed25519 \
  --source ./deploy.sh --remote-path /tmp/deploy.sh
```

## Example 5 — Put a file from Azure Blob Storage to Windows

```bash
remotex file put --host win01 --user Administrator --transport winrm \
  --password 'SuperSecret123!' \
  --source azblob://myaccount/mycontainer/deploy.ps1?sig=... \
  --remote-path C:\temp\deploy.ps1
```

## Example 6 — Fetch a log file from a remote host

```bash
remotex file fetch --host linux01 --user root \
  --key-file ~/.ssh/id_ed25519 \
  --remote-path /var/log/app.log \
  --destination ./app.log
```

## Example 7 — Run built-in tasks via the CLI

```bash
# Connectivity check
remotex exec --inventory inventory/hosts.yaml --group linux \
  --command "uptime; hostname"

# Disk usage
remotex exec --host win01 --user Administrator --transport winrm \
  --password '...' --command "Get-Volume"

# OS info
remotex exec --host linux01 --user root --key-file ~/.ssh/id_ed25519 \
  --command "uname -a; /etc/os-release"
```

Or run them through the web UI — see [Tasks](tasks.md).

## Example 8 — Start the web UI and manage everything in the browser

```bash
export REMOTEX_MASTER_KEY=$(openssl rand -base64 32)
remotex server
```

Open `http://127.0.0.1:3000/` to:
- Add hosts and assign them to groups
- Store credentials encrypted at rest (AES-256-GCM)
- Upload scripts
- Run built-in tasks (ping, disk, osinfo)
- View per-host task run results

## Full example inventory

A ready-to-copy example ships at [`examples/inventory/hosts.example.yaml`](../examples/inventory/hosts.example.yaml). Replace the placeholder credential values before use — never commit real passwords or keys.

## Next steps

- [Inventory](inventory.md) — inventory format and groups
- [CLI Reference](cli-reference.md) — every flag explained
- [Library Reference](library.md) — use remotex as a Rust library
