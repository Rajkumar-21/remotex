# Installation

remotex is a Rust CLI. You need the [Rust toolchain](https://rustup.rs/) installed on the control node. No compiler, SDK, or agent is needed on the target machines.

## Prerequisites

- **Rust** — install via [rustup](https://rustup.rs/)
- **Git** — to clone the repository
- **On Linux/Unix targets** — an SSH daemon (`sshd`) running and reachable
- **On Windows targets** — WinRM (WS-Management) enabled and listening on port 5985 (HTTP) or 5986 (HTTPS)

## Build from source

```bash
git clone https://github.com/Rajkumar-21/remotex.git
cd remotex
cargo build --release
```

The binary lands at `target/release/remotex`.

```bash
./target/release/remotex --help
```

### Verify the build

```bash
./target/debug/remotex exec --help
./target/debug/remotex file put --help
./target/debug/remotex server --help
```

## Run without installing

For a one-off run you don't even need to build:

```bash
cargo run -- exec --host linux01 --user root --key-file ~/.ssh/id_ed25519 --command "uptime"
```

## Cross-compiling for other platforms

remotex has no C dependencies, so cross-compilation is straightforward:

```bash
# Linux target from any host
cargo build --release --target x86_64-unknown-linux-gnu

# Windows target
cargo build --release --target x86_64-pc-windows-msvc
```

Add targets with `rustup target add <target>` first.

## What gets installed where

- **Control node** — the `remotex` binary only. It wraps the system `ssh`/`scp` clients (Linux/Unix targets) and the `winrm-rs` crate (Windows targets).
- **Target machines** — **nothing**. remotex never copies itself to the target and leaves no resident process.

## Install from GitHub Releases (no build required)

You can install remotex directly from GitHub Releases without building from source. The [release workflow](https://github.com/Rajkumar-21/remotex/actions/workflows/release.yml) builds binaries for Linux and Windows on every tagged release.

### Linux / macOS

```bash
curl -sSfL https://raw.githubusercontent.com/Rajkumar-21/remotex/main/install.sh | sh
```

Install a specific version:

```bash
curl -sSfL https://raw.githubusercontent.com/Rajkumar-21/remotex/main/install.sh | sh -s -- --version v0.1.0
```

Upgrade to the latest:

```bash
curl -sSfL https://raw.githubusercontent.com/Rajkumar-21/remotex/main/install.sh | sh -s -- --upgrade
```

Uninstall:

```bash
curl -sSfL https://raw.githubusercontent.com/Rajkumar-21/remotex/main/install.sh | sh -s -- --uninstall
```

The script installs to `/usr/local/bin` (or `~/.local/bin` if that is not writable). Set `REMOTEX_INSTALL_DIR` to override.

### Windows (PowerShell)

```powershell
irm https://raw.githubusercontent.com/Rajkumar-21/remotex/main/install.ps1 | iex
```

Install a specific version:

```powershell
irm https://raw.githubusercontent.com/Rajkumar-21/remotex/main/install.ps1 | iex -- -Version v0.1.0
```

Upgrade:

```powershell
irm https://raw.githubusercontent.com/Rajkumar-21/remotex/main/install.ps1 | iex -- -Upgrade
```

Uninstall:

```powershell
irm https://raw.githubusercontent.com/Rajkumar-21/remotex/main/install.ps1 | iex -- -Uninstall
```

The script installs to `%ProgramFiles%\remotex` (or `%LOCALAPPDATA%\remotex` as a fallback).

### Supported targets

| Target | Asset |
|---|---|
| Linux x86_64 (static, musl) | `remotex-x86_64-unknown-linux-musl` |
| Windows x86_64 | `remotex-x86_64-pc-windows-msvc.exe` |

## Next step

Once installed, head to [Quick Start](quickstart.md) to run your first command.
