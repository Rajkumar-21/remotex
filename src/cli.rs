//! Command-line interface.
//!
//! Example:
//!   remotex exec --host linux01 --user root --key-file ~/.ssh/id_ed25519 --command "uptime"
//!   remotex exec --host win01 --user Administrator --password '...' --transport winrm --command "Get-Process"
//!   remotex file put --host linux01 --user root --key-file ~/.ssh/id_ed25519 --source ./report.txt --remote-path /tmp/report.txt
//!   remotex file put --host win01 --user Administrator --password '...' --transport winrm --source azblob://acct/container/report.txt?sig=... --remote-path C:\temp\report.txt
//!   remotex file fetch --host linux01 --user root --key-file ~/.ssh/id_ed25519 --remote-path /tmp/out.log --dest ./out.log

use crate::inventory::Inventory;
use crate::transport::{
    ConnectionConfig, Credential, FileStore, TransportKind, WinrmAuthMethod, WinrmEncryption,
};
use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(
    name = "remotex",
    version = "0.1.0",
    about = "Agentless remote task runner — SSH (Linux/Unix) and WinRM (Windows), nothing installed on targets"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    /// Execute a command on one or more remote hosts.
    Exec {
        /// Target hostname (or use --inventory/--group).
        #[arg(long)]
        host: Option<String>,
        /// SSH port (default 22) / WinRM port (default 5985).
        #[arg(long)]
        port: Option<u16>,
        /// Remote username.
        #[arg(long)]
        user: String,
        /// Password for authentication (required for winrm; the `ssh` binary
        /// cannot take a password on the command line, so ssh uses --key-file).
        #[arg(long)]
        password: Option<String>,
        /// Path to an SSH private key (required for ssh; key-based auth only).
        #[arg(long)]
        key_file: Option<String>,
        /// Transport: ssh (Linux/Unix) or winrm (Windows).
        #[arg(long, value_enum, default_value_t = TransportKind::Ssh)]
        transport: TransportKind,
        /// Path to an inventory file (YAML).
        #[arg(long)]
        inventory: Option<String>,
        /// Only target hosts in this inventory group.
        #[arg(long)]
        group: Option<String>,
        /// Command to run on the target(s).
        #[arg(long)]
        command: String,
        /// Max concurrent connections.
        #[arg(long, default_value_t = 10)]
        concurrency: usize,
        /// --- SSH security options ---
        /// Path to a known_hosts file for SSH host-key verification
        /// (default: ~/.ssh/remotex_known_hosts).
        #[arg(long)]
        ssh_known_hosts: Option<PathBuf>,
        /// Disable strict SSH host-key checking (insecure; lab only).
        #[arg(long)]
        ssh_no_strict_host_key: bool,
        /// --- WinRM security options ---
        /// Allow WinRM over plaintext HTTP (port 5985) — insecure.
        #[arg(long)]
        winrm_allow_http: bool,
        /// Accept invalid / self-signed WinRM server certificates — insecure.
        #[arg(long)]
        winrm_accept_invalid_certs: bool,
        /// Path to a PEM CA bundle for verifying the WinRM server certificate.
        #[arg(long)]
        winrm_ca_cert: Option<String>,
        /// WinRM authentication method: negotiate (default), ntlm, or basic.
        #[arg(long, value_enum, default_value_t = WinrmAuthMethod::Negotiate)]
        winrm_auth_method: WinrmAuthMethod,
        /// WinRM encryption mode: request (default, fail if downgraded) or never.
        #[arg(long, value_enum, default_value_t = WinrmEncryption::Request)]
        winrm_encryption: WinrmEncryption,
    },
    /// Copy a file from a local path or cloud store to a remote host.
    FilePut {
        /// Target hostname.
        #[arg(long)]
        host: String,
        /// SSH port (default 22) / WinRM port (default 5985).
        #[arg(long)]
        port: Option<u16>,
        /// Remote username.
        #[arg(long)]
        user: String,
        /// Password for authentication (required for winrm).
        #[arg(long)]
        password: Option<String>,
        /// Path to an SSH private key (required for ssh).
        #[arg(long)]
        key_file: Option<String>,
        /// Transport: ssh (Linux/Unix) or winrm (Windows).
        #[arg(long, value_enum, default_value_t = TransportKind::Ssh)]
        transport: TransportKind,
        /// Source file: a local path, or a cloud-store URI:
        ///   azblob://<account>/<container>/<blob>[?sas=...]
        ///   azfiles://<account>/<share>/<path>[?sas=...]
        ///   s3://<bucket>/<key>[?region=<r>][&presigned=<url>]
        ///   https://<presigned-url>
        #[arg(long)]
        source: String,
        /// Destination path on the remote host.
        #[arg(long)]
        remote_path: String,
        /// --- SSH security options ---
        /// Path to a known_hosts file for SSH host-key verification
        /// (default: ~/.ssh/remotex_known_hosts).
        #[arg(long)]
        ssh_known_hosts: Option<PathBuf>,
        /// Disable strict SSH host-key checking (insecure; lab only).
        #[arg(long)]
        ssh_no_strict_host_key: bool,
        /// --- WinRM security options ---
        /// Allow WinRM over plaintext HTTP (port 5985) — insecure.
        #[arg(long)]
        winrm_allow_http: bool,
        /// Accept invalid / self-signed WinRM server certificates — insecure.
        #[arg(long)]
        winrm_accept_invalid_certs: bool,
        /// Path to a PEM CA bundle for verifying the WinRM server certificate.
        #[arg(long)]
        winrm_ca_cert: Option<String>,
        /// WinRM authentication method: negotiate (default), ntlm, or basic.
        #[arg(long, value_enum, default_value_t = WinrmAuthMethod::Negotiate)]
        winrm_auth_method: WinrmAuthMethod,
        /// WinRM encryption mode: request (default, fail if downgraded) or never.
        #[arg(long, value_enum, default_value_t = WinrmEncryption::Request)]
        winrm_encryption: WinrmEncryption,
    },
    /// Start the web backend + UI for managing inventory, credentials, scripts
    /// and tasks (requires REMOTEX_MASTER_KEY).
    Server {
        /// Address to bind the HTTP server to.
        #[arg(long, default_value = "127.0.0.1:3000")]
        bind: String,
        /// Path to the SQLite database file.
        #[arg(long, default_value = "remotex.db")]
        database: String,
        /// Directory for storing uploaded scripts.
        #[arg(long, default_value = "scripts")]
        scripts_dir: String,
        /// Require this bearer token on every API request. When unset, the API
        /// is unauthenticated (insecure; local use only).
        #[arg(long, env = "REMOTEX_ADMIN_TOKEN")]
        admin_token: Option<String>,
    },
    /// Copy a file from a remote host to a local path or cloud store.
    FileFetch {
        /// Target hostname.
        #[arg(long)]
        host: String,
        /// SSH port (default 22) / WinRM port (default 5985).
        #[arg(long)]
        port: Option<u16>,
        /// Remote username.
        #[arg(long)]
        user: String,
        /// Password for authentication (required for winrm).
        #[arg(long)]
        password: Option<String>,
        /// Path to an SSH private key (required for ssh).
        #[arg(long)]
        key_file: Option<String>,
        /// Transport: ssh (Linux/Unix) or winrm (Windows).
        #[arg(long, value_enum, default_value_t = TransportKind::Ssh)]
        transport: TransportKind,
        /// Path on the remote host to fetch.
        #[arg(long)]
        remote_path: String,
        /// Destination file: a local path, or a cloud-store URI (same forms as
        /// `--source` on `file put`).
        #[arg(long)]
        destination: String,
        /// --- SSH security options ---
        /// Path to a known_hosts file for SSH host-key verification
        /// (default: ~/.ssh/remotex_known_hosts).
        #[arg(long)]
        ssh_known_hosts: Option<PathBuf>,
        /// Disable strict SSH host-key checking (insecure; lab only).
        #[arg(long)]
        ssh_no_strict_host_key: bool,
        /// --- WinRM security options ---
        /// Allow WinRM over plaintext HTTP (port 5985) — insecure.
        #[arg(long)]
        winrm_allow_http: bool,
        /// Accept invalid / self-signed WinRM server certificates — insecure.
        #[arg(long)]
        winrm_accept_invalid_certs: bool,
        /// Path to a PEM CA bundle for verifying the WinRM server certificate.
        #[arg(long)]
        winrm_ca_cert: Option<String>,
        /// WinRM authentication method: negotiate (default), ntlm, or basic.
        #[arg(long, value_enum, default_value_t = WinrmAuthMethod::Negotiate)]
        winrm_auth_method: WinrmAuthMethod,
        /// WinRM encryption mode: request (default, fail if downgraded) or never.
        #[arg(long, value_enum, default_value_t = WinrmEncryption::Request)]
        winrm_encryption: WinrmEncryption,
    },
}

/// Build a [`ConnectionConfig`] from parsed CLI flags for a single `--host`.
pub fn connection_config(
    host: &str,
    port: Option<u16>,
    user: &str,
    password: Option<String>,
    key_file: Option<String>,
    transport: TransportKind,
    ssh_known_hosts: Option<PathBuf>,
    ssh_no_strict_host_key: bool,
    winrm_allow_http: bool,
    winrm_accept_invalid_certs: bool,
    winrm_ca_cert: Option<String>,
    winrm_auth_method: WinrmAuthMethod,
    winrm_encryption: WinrmEncryption,
) -> anyhow::Result<ConnectionConfig> {
    let port = match (port, transport) {
        (Some(p), _) => p,
        (None, TransportKind::Winrm) => 5985,
        (None, TransportKind::Ssh) => 22,
    };

    let credential = match transport {
        TransportKind::Ssh => {
            let path = key_file.ok_or_else(|| {
                anyhow::anyhow!("--key-file is required for the ssh transport")
            })?;
            let key_data = std::fs::read_to_string(&path).map_err(|e| {
                anyhow::anyhow!("read ssh key '{path}': {e}")
            })?;
            Credential::PrivateKey {
                key_data,
                passphrase: None,
            }
        }
        TransportKind::Winrm => {
            let password =
                password.ok_or_else(|| anyhow::anyhow!("--password is required for the winrm transport"))?;
            Credential::Password(password)
        }
    };

    Ok(ConnectionConfig {
        host: host.to_string(),
        port,
        username: user.to_string(),
        credential,
        ssh_known_hosts,
        ssh_strict_host_key_checking: !ssh_no_strict_host_key,
        winrm_require_https: !winrm_allow_http,
        winrm_accept_invalid_certs,
        winrm_ca_cert,
        winrm_auth_method,
        winrm_encryption,
        ..Default::default()
    })
}

/// Parse a YAML inventory file into an [`Inventory`].
pub fn load_inventory(path: &str) -> anyhow::Result<Inventory> {
    let content = std::fs::read_to_string(path)?;
    let inventory: Inventory = serde_yaml::from_str(&content)?;
    Ok(inventory)
}

/// Split `spec` into `(path, query)` at the first `?`.
fn split_query(spec: &str) -> (&str, Option<&str>) {
    match spec.find('?') {
        Some(i) => (&spec[..i], Some(&spec[i + 1..])),
        None => (spec, None),
    }
}

/// Parse a `--source`/`--destination` spec into a [`FileStore`].
pub fn parse_file_store(spec: &str) -> anyhow::Result<FileStore> {
    if let Some(rest) = spec.strip_prefix("azblob://") {
        let (path_part, sas_token) = split_query(rest);
        let parts: Vec<&str> = path_part.splitn(3, '/').collect();
        if parts.len() != 3 {
            anyhow::bail!("azblob URI must be azblob://<account>/<container>/<blob>");
        }
        Ok(FileStore::AzureBlob {
            account_name: Some(parts[0].to_string()),
            container: parts[1].to_string(),
            blob: parts[2].to_string(),
            sas_token: sas_token.map(|s| s.to_string()),
        })
    } else if let Some(rest) = spec.strip_prefix("azfiles://") {
        let (path_part, sas_token) = split_query(rest);
        let parts: Vec<&str> = path_part.splitn(3, '/').collect();
        if parts.len() != 3 {
            anyhow::bail!("azfiles URI must be azfiles://<account>/<share>/<path>");
        }
        Ok(FileStore::AzureFileShare {
            account_name: Some(parts[0].to_string()),
            share: parts[1].to_string(),
            path: parts[2].to_string(),
            sas_token: sas_token.map(|s| s.to_string()),
        })
    } else if let Some(rest) = spec.strip_prefix("s3://") {
        let (path_part, query) = split_query(rest);
        let parts: Vec<&str> = path_part.splitn(2, '/').collect();
        if parts.len() != 2 {
            anyhow::bail!("s3 URI must be s3://<bucket>/<key>");
        }
        let bucket = parts[0].to_string();
        let key = parts[1].to_string();
        let mut region = None;
        let mut presigned_url = None;
        if let Some(q) = query {
            for param in q.split('&') {
                if let Some((name, value)) = param.split_once('=') {
                    match name {
                        "region" => region = Some(value.to_string()),
                        "presigned" => presigned_url = Some(value.to_string()),
                        _ => {}
                    }
                }
            }
        }
        Ok(FileStore::Awss3 {
            bucket,
            key,
            region,
            presigned_url,
        })
    } else if let Some(rest) = spec.strip_prefix("https://").or_else(|| spec.strip_prefix("http://")) {
        // A raw presigned/HTTP URL: AWS S3 presigned URL or an object URL with
        // auth embedded in the query string.
        let key = rest.rsplit('/').next().unwrap_or("object").to_string();
        Ok(FileStore::Awss3 {
            bucket: String::new(),
            key,
            region: None,
            presigned_url: Some(spec.to_string()),
        })
    } else {
        Ok(FileStore::Local {
            path: PathBuf::from(spec),
        })
    }
}
