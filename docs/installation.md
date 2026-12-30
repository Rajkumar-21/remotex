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

## Next step

Once built, head to [Quick Start](quickstart.md) to run your first command.
