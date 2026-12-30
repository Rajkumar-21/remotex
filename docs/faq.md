# FAQ & Troubleshooting

## General

### What is remotex?

remotex is an agentless remote task runner for Linux and Windows. You run commands, put files, and fetch files on remote hosts from a control node — over SSH (Linux/Unix) and WinRM (Windows) — with nothing installed on the targets.

### Do I need to install anything on target machines?

**No.** Linux/Unix targets need only an SSH daemon (already present). Windows targets need only WinRM (already built in). remotex never copies itself to the target and leaves no resident process.

### Is remotex a configuration-management tool like Ansible?

No — it's deliberately not a playbook engine. It runs commands and transfers files with per-host results. If you need idempotent state management, pair remotex with a CM tool or use it as the execution layer behind your own automation.

## Installation & build

### `cargo build` fails with missing dependencies

remotex has no C dependencies, but it does need the Rust toolchain. Install via [rustup](https://rustup.rs/) and run `cargo build --release`.

### Can I cross-compile?

Yes. remotex is pure Rust:

```bash
rustup target add x86_64-unknown-linux-gnu
cargo build --release --target x86_64-unknown-linux-gnu
```

## SSH

### "password auth over SSH is not supported"

The `ssh` binary cannot take a password on the command line. Use key-based auth (`--key-file` with a private key) for Linux/Unix targets, or install `sshpass`.

### Encrypted private keys (passphrase) not supported

remotex currently requires an unencrypted SSH private key. Remove the passphrase from your key, or use the `ssh-agent` pattern externally.

### Host key checking

remotex connects with `StrictHostKeyChecking=accept-new` and `UserKnownHostsFile=/dev/null` for unattended operation. New host keys are accepted automatically.

## WinRM

### Connection refused on port 5985

Make sure WinRM is enabled and listening on the Windows target:

```powershell
# Enable WinRM (run as Administrator)
Enable-PSRemoting -Force

# Check the listener
winrm quickconfig
```

Use `--port 5986` for WinRM over HTTPS.

### "WinRM does not use SSH keys"

WinRM authenticates with a password (`Credential::Password`). Provide `--password` for Windows targets; `--key-file` is for SSH only.

## Secrets

### `REMOTEX_MASTER_KEY` is not set

The web UI server requires this variable. Generate a 32-byte base64 key:

```bash
export REMOTEX_MASTER_KEY=$(openssl rand -base64 32)
remotex server
```

### `REMOTEX_MASTER_KEY must decode to exactly 32 bytes`

`openssl rand -base64 32` produces a valid key. Do not truncate or pad it yourself.

## Cloud storage

### Azure Blob / File Share URL format

```
azblob://<account>/<container>/<blob>?<sas_token>
azfiles://<account>/<share>/<path>?<sas_token>
```

Append the SAS token as the query string.

### AWS S3 presigned URL

Use `s3://<bucket>/<key>?presigned=<url>` to pass a presigned URL directly, or omit `presigned` for regional virtual-hosted URLs (public buckets or environments with AWS credentials).

## Web UI

### Server won't start

- Make sure `REMOTEX_MASTER_KEY` is set.
- Make sure the bind port (`--bind`, default `127.0.0.1:3000`) is free.
- The database file (`--database`, default `remotex.db`) must be writable.

### Credentials not showing plaintext

By design — only the ID and name of a credential are exposed in the UI. Plaintext is decrypted in memory at run time and never displayed or written to disk.

## Results

### A host shows `failed` with no stdout/stderr

Check the `error` field in the result — it contains the transport error (auth failure, connect timeout, command not found, etc.).

## Contributing

Bug reports, feature requests, and pull requests are welcome on [GitHub](https://github.com/Rajkumar-21/remotex).
