# Secrets Management

remotex never writes plaintext passwords or private keys to inventory YAML or disk. Credentials are supplied in one of three ways — the same envelope encryption pattern as Kubernetes Secrets or HashiCorp Vault:

1. **Runtime CLI flags** — ad-hoc, nothing stored
2. **Encrypted database via web UI** — AES-256-GCM, `REMOTEX_MASTER_KEY`
3. **External secret store** — Vault / Kubernetes Secrets pattern

## Method 1 — Runtime CLI flags (ad-hoc, nothing stored)

Pass credentials directly on the command line. Nothing is persisted.

```bash
# SSH host, key-based (no password on target)
remotex exec --host linux01 --user root --key-file ~/.ssh/id_ed25519 --command "uptime"

# Windows host over WinRM, password at runtime
remotex exec --host win01 --user Administrator --transport winrm \
  --password 'SuperSecret123!' --command "Get-ComputerInfo"
```

SSH is key-based only — the `ssh` binary cannot take a password on the command line.

## Method 2 — Encrypted database via web UI

Store hosts and credentials in SQLite. Credential payloads are encrypted at rest with **AES-256-GCM** using `REMOTEX_MASTER_KEY`. Only the ID and name of a credential are ever exposed; plaintext is decrypted in memory at run time and discarded after the session closes.

```bash
export REMOTEX_MASTER_KEY=$(openssl rand -base64 32)
cargo run -- server
```

Open `http://127.0.0.1:3000/` to add hosts, credentials, scripts, and run tasks through the browser.

`REMOTEX_MASTER_KEY` must decode to exactly 32 bytes. Generate one with:

```bash
openssl rand -base64 32
```

### How encryption works

`Crypto::from_env()` reads `REMOTEX_MASTER_KEY` (base64 of a 32-byte key) and builds an `Aes256Gcm` cipher. Each encrypted value:

1. Gets a random 12-byte nonce (via `OsRng`)
2. Is encrypted with AES-256-GCM
3. Is encoded as base64(`nonce || ciphertext`)

Because the nonce is random, the same plaintext encrypts to a different token every time — no two stored credentials look alike.

## Method 3 — External secret store (Vault / K8s Secrets pattern)

remotex is designed to plug into external secret stores the same way Kubernetes Secrets or HashiCorp Vault work:

- **Control node** holds the `REMOTEX_MASTER_KEY` (your envelope/root key).
- **Database** holds `encrypted_args` (AES-256-GCM ciphertext of the credential), analogous to a Kubernetes Secret object.
- **Runtime** decrypts only when a task runs, keeps the plaintext in memory, and discards it after the transport session closes.

To integrate with an external Vault, replace `Crypto::from_env()` in `src/main.rs` (`run_server`) with a call that fetches the master key from Vault at startup, or fetch per-credential plaintext from Vault and pass it directly to `ConnectionConfig.credential`.

## Comparison

| Method | Stored on disk? | Encrypted? | Best for |
|---|---|---|---|
| CLI flags | No | N/A | Ad-hoc, one-off commands |
| Web UI database | Yes (SQLite) | Yes — AES-256-GCM | Team use, recurring targets |
| External secret store | No (fetched at runtime) | Yes | Vault/K8s environments |

## Security notes

- Never commit real passwords or private keys to the inventory YAML.
- Treat `REMOTEX_MASTER_KEY` like a root key — rotate it if compromised, and re-encrypt all stored credentials.
- Encrypted database backups are safe to store, but the master key must never be backed up alongside them in plaintext.

## Next steps

- [CLI Reference](cli-reference.md) — --key-file, --password flags
- [Web Server & UI](server-ui.md) — managing encrypted credentials in the browser
- [Library Reference](library.md) — `Crypto` and `Credential` APIs
