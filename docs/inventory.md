# Inventory

The inventory is a YAML file describing your target hosts, their connection parameters, credentials, and groups. You load it with `--inventory <file.yaml>` and optionally filter by `--group <name>`.

## Format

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
        key_data: "ssh-ed25519 AAAAB3NzaC1yc2EAAAADAQABAAABgQ..."
        passphrase: null
    groups: [linux, web]
  - hostname: win01.example.com
    port: 5985
    username: Administrator
    transport_kind: Winrm
    credential:
      kind: Password
      args: SuperSecret123!
    groups: [windows]
  - hostname: win02.example.com
    port: 5986
    username: Administrator
    transport_kind: Winrm
    credential:
      kind: Password
      args: OtherPass456!
    groups: [windows, psremoting]
```

### Host fields

| Field | Type | Required | Default | Description |
|---|---|---|---|---|
| `hostname` | string | yes | — | Target hostname or IP |
| `port` | integer | no | 22 (SSH) / 5985 (WinRM) | SSH or WinRM port |
| `username` | string | yes | — | Remote login username |
| `transport_kind` | string | no | `Ssh` | `Ssh` or `Winrm` |
| `credential` | object | no | `null` | Authentication credential (see below) |
| `groups` | list of strings | no | `[]` | Groups this host belongs to |

### Credential fields

Credentials use a tagged envelope so YAML stays simple:

```yaml
credential:
  kind: PrivateKey            # or Password
  args:
    key_data: "..."           # for PrivateKey: the private key text
    passphrase: null          # for PrivateKey: passphrase (not yet supported; must be null)
```

```yaml
credential:
  kind: Password
  args: SuperSecret123!       # for Password: the password string
```

> ⚠️ SSH password auth is **not** supported directly by the `ssh` binary — use `PrivateKey` (key-based auth) for Linux/Unix targets, or install `sshpass`. WinRM requires `Password`.

## Groups

Groups let you run a command against a subset of hosts:

```bash
remotex exec --inventory inventory/hosts.yaml --group linux --command "uptime"
remotex exec --inventory inventory/hosts.yaml --group windows --command "Get-Date"
```

Leave `--group` off to run against every host in the inventory.

## Example inventory (mixed fleet)

A complete, copy-pasteable example lives at [`examples/inventory/hosts.example.yaml`](../examples/inventory/hosts.example.yaml):

```yaml
hosts:
  - hostname: linux01.example.com
    port: 22
    username: root
    transport_kind: Ssh
    credential:
      kind: PrivateKey
      args:
        key_data: "PLACE_YOUR_SSH_PRIVATE_KEY_HERE"
        passphrase: null
    groups: [linux]
  - hostname: win01.example.com
    port: 5985
    username: Administrator
    transport_kind: Winrm
    credential:
      kind: Password
      args: PLACE_YOUR_WINDOWS_PASSWORD_HERE
    groups: [windows]
```

> **Never commit real credentials.** Replace placeholder values with your own at runtime, or use the encrypted web UI database ([Secrets Management](secrets.md)) instead of inline credentials.

## Loading the inventory programmatically

remotex can also be used as a Rust library — see [Library Reference](library.md) for how to build an `Inventory` and run commands programmatically.

## Next steps

- [Transports](transports.md) — SSH and WinRM transport details
- [Secrets Management](secrets.md) — avoid inline credentials
- [CLI Reference](cli-reference.md) --inventory and --group flags
- [Examples](examples.md) — full inventory scenarios
