# Examples — remotex

This folder contains example configuration and usage patterns for the
[remotex](..) agentless remote task runner.

## Files

- `inventory/hosts.example.yaml` — sample YAML inventory with SSH (Linux) and
  WinRM (Windows) hosts, grouped by role.

## Secrets management (no hard-coded credentials)

remotex never stores plaintext credentials in inventory YAML or on disk.
Instead, use one of these three methods to supply credentials:

### 1. Runtime CLI flags (ad-hoc)

Pass credentials directly on the command line. Nothing is persisted.

```bash
# SSH host, key-based (no password on target)
remotex exec --host linux01 --user root \
  --key-file ~/.ssh/id_ed25519 --command "uptime"

# Windows host over WinRM, password at runtime
remotex exec --host win01 --user Administrator --transport winrm \
  --password 'SuperSecret123!' --command "Get-ComputerInfo"
```

### 2. Inventory YAML (stored, encrypted at rest)

Credentials can be defined inline in the inventory YAML (see
`inventory/hosts.example.yaml`). When used through the web UI, credentials are
stored in SQLite encrypted with AES-256-GCM using the `REMOTEX_MASTER_KEY`
environment variable. Only an ID and name are ever exposed — the plaintext is
decrypted in memory at run time and never written to disk.

Set the master key before starting the server:

```bash
export REMOTEX_MASTER_KEY=$(openssl rand -base64 32)
cargo run -- server
```

Then use the web UI at `http://127.0.0.1:3000/` to add hosts, credentials,
scripts, and run tasks.

### 3. External secret store pattern (Kubernetes Secrets / Vault)

remotex is designed to plug into external secret stores the same way
Kubernetes Secrets or HashiCorp Vault work:

- **Control node** holds the `REMOTEX_MASTER_KEY` (your envelope/root key).
- **Database** holds `encrypted_args` (AES-256-GCM ciphertext of the
  credential), analogous to a Kubernetes Secret object.
- **Runtime** decrypts only when a task runs, keeps the plaintext in memory,
  and discards it after the transport session closes.

To integrate with an external Vault, replace `Crypto::from_env()` in
`src/main.rs` (`run_server`) with a call that fetches the master key from
Vault at startup, or fetch per-credential plaintext from Vault and pass it
directly to `ConnectionConfig.credential`.

## Built-in tasks

Available through the web UI (Tasks → Run a task):

| Task     | SSH (Linux) command         | WinRM (Windows) command         |
|----------|-----------------------------|---------------------------------|
| ping     | `uptime; hostname`          | `Get-Date; $env:COMPUTERNAME`   |
| disk     | `df -h`                     | `Get-Volume` with usage %       |
| osinfo   | `uname -a; /etc/os-release` | `Get-ComputerInfo`              |

## CLI quick reference

```bash
# Run a command on one host
remotex exec --host linux01 --user root --key-file ~/.ssh/id_ed25519 \
  --command "df -h"

# Run a command on all hosts in an inventory group
remotex exec --inventory inventory/hosts.example.yaml --group web \
  --command "uptime"

# Put a file from local or cloud store to a remote host
remotex file put --host linux01 --user root --key-file ~/.ssh/id_ed25519 \
  --source ./report.txt --remote-path /tmp/report.txt

# Put a file from Azure Blob Storage to a remote host
remotex file put --host win01 --user Administrator --transport winrm \
  --password '...' \
  --source azblob://myaccount/mycontainer/report.txt?sig=... \
  --remote-path C:\temp\report.txt

# Fetch a file from a remote host
remotex file fetch --host linux01 --user root --key-file ~/.ssh/id_ed25519 \
  --remote-path /tmp/out.log --destination ./out.log

# Start the web UI server
REMOTEX_MASTER_KEY=$(openssl rand -base64 32) cargo run -- server
```
