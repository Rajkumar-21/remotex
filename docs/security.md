# Security

remotex is designed to be **secure by default**. Wire encryption, host/certificate
verification, at-rest encryption, and secret zeroization are all enabled unless
you explicitly opt out.

## Threat model

remotex assumes:

- The **control node** is trusted by its operator and holds `REMOTEX_MASTER_KEY`
  and any admin token.
- The **network** between control node and targets may be hostile (MITM,
  eavesdropping, traffic modification).
- Targets are **passive** — nothing is installed on them. They run only the
  SSH daemon (Linux/Unix) or the built-in WinRM listener (Windows) already
  present on the host.
- Local users on a target may attempt temp-file races or other same-host
  attacks.

remotex does **not** protect against:

- A compromised control node (the attacker obtains `REMOTEX_MASTER_KEY` and can
  decrypt all credentials, run commands on all targets, and read all task
  results).
- A compromised target (the attacker controls the target's shell/WinRM listener).
- Side-channel attacks (swap, core dumps, cold boot) — secrets are zeroized
  after use, but the control node's memory is not otherwise hardened.

## Wire encryption

### SSH (Linux / macOS / Unix)

The system `ssh` client encrypts the entire session — command, output, and
key exchange are protected by the SSH transport layer.

Host keys are verified strictly by default against a `known_hosts` file
(`~/.ssh/remotex_known_hosts`). Unknown hosts are rejected. Enroll a host's key
out of band and verify its fingerprint before first connect:

```bash
# Enroll a host key (verify the fingerprint out of band first!)
ssh-keyscan -H linux01.example.com >> ~/.ssh/remotex_known_hosts

remotex exec --host linux01 --user root \
  --key-file ~/.ssh/id_ed25519 --command "uptime"
```

To disable verification (insecure; lab only):

```bash
remotex exec --host linux01 --user root --key-file ~/.ssh/id_ed25519 \
  --ssh-no-strict-host-key --command "uptime"
```

### WinRM (Windows)

WinRM uses HTTPS (port 5986) by default. Plaintext HTTP (5985) is refused:

```bash
# Default — HTTPS required
remotex exec --host win01 --user Administrator --transport winrm --port 5986 \
  --password '...' --command "Get-ComputerInfo"
```

Server certificates are validated against a trusted CA. For self-signed or
internal-CA listeners, supply a CA bundle:

```bash
remotex exec --host win01 --user Administrator --transport winrm --port 5986 \
  --winrm-ca-cert /path/to/ca.pem --password '...' --command "Get-ComputerInfo"
```

To allow invalid certs (insecure; lab only):

```bash
remotex exec --host win01 --user Administrator --transport winrm --port 5986 \
  --winrm-accept-invalid-certs --password '...' --command "Get-ComputerInfo"
```

Authentication defaults to Negotiate (Kerberos-preferred); encryption mode is
`request` (fail if the server downgrades to plaintext).

## Control-node security

### Web UI / API authentication

The server binds to `127.0.0.1:3000` by default. Set an admin token to require
a bearer token on every API request:

```bash
export REMOTEX_MASTER_KEY=$(openssl rand -base64 32)
export REMOTEX_ADMIN_TOKEN="<strong-random-token>"
remotex server
```

Clients send:

```bash
curl -H "Authorization: Bearer <token>" http://127.0.0.1:3000/api/inventory/hosts
```

Without `REMOTEX_ADMIN_TOKEN` the API is unauthenticated — only bind to
localhost, or place a TLS-terminating reverse proxy in front.

### Credentials at rest

Stored credentials are encrypted with **AES-256-GCM**, a random nonce per
value, and associated data bound to the credential's database row (so
ciphertext cannot be swapped between rows). Plaintext is decrypted in memory
only during a run and zeroized afterward.

Task results and script contents are also encrypted at rest with the same
AES-256-GCM + AAD pattern.

### Script temp files

Scripts written to targets use unpredictable per-run paths (e.g.
`/tmp/remotex-script-<uuid>.sh` on Linux) to avoid temp-file races, and are
removed after execution.

## CLI security reference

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

## Hardening checklist

Before exposing remotex beyond a single trusted host:

- [ ] Generate `REMOTEX_MASTER_KEY` with `openssl rand -base64 32` and protect it
      (restrict file perms, never commit to version control).
- [ ] Bind the server to `127.0.0.1` unless you have a reverse proxy with TLS
      and authentication in front.
- [ ] Set `REMOTEX_ADMIN_TOKEN` for API access.
- [ ] Use SSH host-key verification (do not use `--ssh-no-strict-host-key`).
- [ ] Use WinRM HTTPS (5986) with a trusted CA (do not use `--winrm-allow-http`
      or `--winrm-accept-invalid-certs`).
- [ ] Avoid passing secrets on the CLI where possible; prefer stored encrypted
      credentials via the web UI.
- [ ] Verify release asset SHA256 checksums before installing.

## Next steps

- [Transports](transports.md) — SSH & WinRM connection details
- [Secrets Management](secrets.md) — credentials without plaintext on disk
- [CLI Reference](cli-reference.md) — all flags including security options
