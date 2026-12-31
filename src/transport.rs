//! Core transport abstraction.
//!
//! Every connection mechanism (SSH, WinRM, ...) implements [`Transport`]. The
//! control node drives all operations; the target machine runs nothing special.

use async_trait::async_trait;
use clap::ValueEnum;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use thiserror::Error;
use zeroize::Zeroize;

/// Result of executing a command on a remote host.
#[derive(Debug, Clone)]
pub struct CommandOutput {
    pub exit_status: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

/// Where file bytes live or should go: a local path, or an object in a cloud
/// store. The control node reads from `source` on `put_file` and writes to
/// `destination` on `fetch_file`; nothing is read from or written to the
/// target machine beyond the remote path itself.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", content = "args")]
pub enum FileStore {
    /// A file on the control node's filesystem.
    Local { path: PathBuf },
    /// An Azure Blob Storage object.
    ///
    /// `sas_token`, when present, is appended to the blob URL as the query
    /// string (e.g. `?sv=...&sig=...`). `account_name` builds
    /// `https://<account>.blob.core.windows.net/<container>/<blob>`.
    AzureBlob {
        container: String,
        blob: String,
        sas_token: Option<String>,
        account_name: Option<String>,
    },
    /// An Azure File Share file.
    ///
    /// URL: `https://<account>.file.core.windows.net/<share>/<path>` with an
    /// optional SAS token in the query string.
    AzureFileShare {
        share: String,
        path: String,
        sas_token: Option<String>,
        account_name: Option<String>,
    },
    /// An AWS S3 object.
    ///
    /// When `presigned_url` is present it is used as-is (GET for download,
    /// PUT for upload). Otherwise a regional virtual-hosted URL
    /// `https://<bucket>.s3.<region>.amazonaws.com/<key>` is built, which only
    /// works for public buckets or when the environment carries AWS credentials
    /// understood by the HTTP client.
    Awss3 {
        bucket: String,
        key: String,
        region: Option<String>,
        presigned_url: Option<String>,
    },
}

/// Upload a file to a remote host: read bytes from `source`, write to
/// `remote_path` on the target.
#[derive(Debug, Clone)]
pub struct FilePut {
    pub source: FileStore,
    pub remote_path: String,
}

/// Download a file from a remote host: read `remote_path` from the target,
/// write bytes to `destination`.
#[derive(Debug, Clone)]
pub struct FileFetch {
    pub remote_path: String,
    pub destination: FileStore,
}

/// All transport-level errors.
#[derive(Error, Debug)]
pub enum TransportError {
    #[error("connect failed: {0}")]
    Connect(String),
    #[error("authentication failed: {0}")]
    Auth(String),
    #[error("command execution failed: {0}")]
    Exec(String),
    #[error("file transfer failed: {0}")]
    Transfer(String),
    #[error("session closed")]
    Closed,
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Other(String),
}

pub type TransportResult<T> = Result<T, TransportError>;

/// A credential bundle for authenticating to a remote host.
///
/// Serialized with an internal `kind` tag so YAML inventories stay simple
/// (`kind: Password` / `kind: PrivateKey` + `args`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", content = "args")]
pub enum Credential {
    Password(String),
    PrivateKey { key_data: String, passphrase: Option<String> },
}

impl Zeroize for Credential {
    fn zeroize(&mut self) {
        match self {
            Credential::Password(p) => p.zeroize(),
            Credential::PrivateKey { key_data, passphrase } => {
                key_data.zeroize();
                passphrase.zeroize();
            }
        }
    }
}

/// Connection parameters for a single host.
#[derive(Debug, Clone)]
pub struct ConnectionConfig {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub credential: Credential,
    /// Seconds before a connection attempt times out.
    pub connect_timeout_secs: u64,
    /// Seconds before a command times out.
    pub command_timeout_secs: u64,
    /// Directory used to stage cloud-storage objects before they are pushed to
    /// the remote host (or after they are pulled from it). `None` uses a
    /// `.remotex-staging` folder inside the OS temp directory.
    pub staging_dir: Option<PathBuf>,

    // --- SSH security -------------------------------------------------------
    /// Path to a `known_hosts` file used to verify SSH host keys. When `None`,
    /// a default `~/.ssh/remotex_known_hosts` is used.
    pub ssh_known_hosts: Option<PathBuf>,
    /// Strictly verify SSH host keys against `known_hosts` (default `true`).
    /// When `false`, unknown host keys are accepted (insecure, lab-only).
    pub ssh_strict_host_key_checking: bool,

    // --- WinRM security -----------------------------------------------------
    /// Require HTTPS (5986) for WinRM. When `true` (default), connecting to
    /// plaintext port 5985 returns an error unless `--insecure-winrm-http` is
    /// explicitly passed.
    pub winrm_require_https: bool,
    /// Accept invalid / self-signed server certificates (default `false`).
    /// When `false`, the server certificate must chain to a trusted CA.
    pub winrm_accept_invalid_certs: bool,
    /// Optional path to a PEM CA bundle used to verify the WinRM server cert.
    pub winrm_ca_cert: Option<String>,
    /// WinRM authentication method: `negotiate` (default, prefers Kerberos),
    /// `ntlm`, or `basic`.
    pub winrm_auth_method: WinrmAuthMethod,
    /// WinRM encryption mode: `request` (default, fail if the server
    /// downgrades to plaintext) or `never`.
    pub winrm_encryption: WinrmEncryption,
}

/// WinRM authentication methods.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, clap::ValueEnum)]
pub enum WinrmAuthMethod {
    #[default]
    #[value(name = "negotiate")]
    Negotiate,
    #[value(name = "ntlm")]
    Ntlm,
    #[value(name = "basic")]
    Basic,
}

/// WinRM encryption modes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, clap::ValueEnum)]
pub enum WinrmEncryption {
    /// Require encryption; fail if the server does not encrypt (default).
    #[default]
    #[value(name = "request")]
    Request,
    /// Allow unencrypted connections (insecure).
    #[value(name = "never")]
    Never,
}

impl Default for ConnectionConfig {
    fn default() -> Self {
        Self {
            host: "localhost".into(),
            port: 22,
            username: "root".into(),
            credential: Credential::Password(String::new()),
            connect_timeout_secs: 30,
            command_timeout_secs: 300,
            staging_dir: None,
            ssh_known_hosts: None,
            ssh_strict_host_key_checking: true,
            winrm_require_https: true,
            winrm_accept_invalid_certs: false,
            winrm_ca_cert: None,
            winrm_auth_method: WinrmAuthMethod::Negotiate,
            winrm_encryption: WinrmEncryption::Request,
        }
    }
}

impl Zeroize for ConnectionConfig {
    fn zeroize(&mut self) {
        self.host.zeroize();
        self.username.zeroize();
        self.credential.zeroize();
        // staging_dir / ssh_known_hosts are filesystem paths, not secrets.
        self.winrm_ca_cert.zeroize();
        // numeric / enum fields carry no secrets, but reset to defaults anyway
        self.port = 0;
        self.connect_timeout_secs = 0;
        self.command_timeout_secs = 0;
        self.ssh_strict_host_key_checking = true;
        self.winrm_require_https = true;
        self.winrm_accept_invalid_certs = false;
        self.winrm_auth_method = WinrmAuthMethod::Negotiate;
        self.winrm_encryption = WinrmEncryption::Request;
    }
}

/// The transport trait every connection backend implements.
///
/// # Safety / contract
///
/// - `connect` must establish an authenticated session and return a handle.
/// - `exec_command` runs a command and captures stdout/stderr/exit code.
/// - `put_file` / `fetch_file` move files between control node and target.
/// - `close` cleanly tears down the session.
#[async_trait]
pub trait Transport: Send + Sync + std::fmt::Debug {
    /// Human-readable name of the transport (e.g. `"ssh"` or `"winrm"`).
    fn name(&self) -> &'static str;

    /// Connect and authenticate to the remote host.
    async fn connect(&mut self, config: ConnectionConfig) -> TransportResult<()>;

    /// Execute a command on the remote host.
    async fn exec_command(&mut self, command: &str) -> TransportResult<CommandOutput>;

    /// Upload a file to the remote host, from a local path or cloud store.
    async fn put_file(&mut self, transfer: FilePut) -> TransportResult<()>;

    /// Download a file from the remote host, to a local path or cloud store.
    async fn fetch_file(&mut self, transfer: FileFetch) -> TransportResult<()>;

    /// Close the session.
    async fn close(&mut self) -> TransportResult<()>;
}

/// Which wire protocol to use for a host.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, ValueEnum, Serialize, Deserialize)]
pub enum TransportKind {
    /// Linux/Unix over SSH (system `ssh` client).
    #[default]
    Ssh,
    /// Windows over WinRM / WS-Management (HTTP 5985 / HTTPS 5986).
    Winrm,
}

impl std::fmt::Display for TransportKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TransportKind::Ssh => write!(f, "ssh"),
            TransportKind::Winrm => write!(f, "winrm"),
        }
    }
}

/// Build a boxed `Transport` for the given kind.
pub fn make_transport(kind: TransportKind) -> Result<Box<dyn Transport>, TransportError> {
    match kind {
        TransportKind::Ssh => Ok(Box::new(crate::ssh::SshTransport::new())),
        #[cfg(windows)]
        TransportKind::Winrm => Ok(Box::new(crate::winrm::WinrmTransport::new())),
        #[cfg(not(windows))]
        TransportKind::Winrm => Err(TransportError::Other(
            "WinRM transport is only available on Windows".into(),
        )),
    }
}
