//! # remotex
//!
//! Agentless remote task runner. Run commands on remote Linux and Windows
//! machines from your terminal — over SSH (Linux/Unix) and WinRM
//! (Windows) — with **no agent, no Python, and no runtime installed on the
//! target machines**. The control node drives everything; the target is passive.
//!
//! - **Linux/Unix** → SSH (system `ssh` client, key-based auth)
//! - **Windows** → WinRM / WS-Management over HTTP/HTTPS (5985/5986)
//!
//! Both transports share one [`Transport`] trait, and [`executor::run_command`]
//! runs one command across many hosts concurrently, collecting per-host
//! [`HostResult`](executor::HostResult)s.
//!
//! The crate is both a CLI (`remotex exec …`) and a library you can depend on
//! from other projects.

pub mod cli;
pub mod cloud;
pub mod crypto;
pub mod executor;
pub mod inventory;
pub mod ssh;
pub mod transport;

#[cfg(windows)]
pub mod winrm;

// Web backend + UI (compiled in always; gated behind the `server` CLI subcommand).
pub mod server;

pub use transport::{
    CommandOutput, FileFetch, FilePut, FileStore, Transport, TransportError, TransportKind,
};
