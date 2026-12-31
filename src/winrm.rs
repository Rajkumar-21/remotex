//! WinRM (WS-Management) transport for Windows targets.
//!
//! Uses [`winrm-rs`](https://docs.rs/winrm-rs) — an async WinRM client. Windows
//! targets run WinRM (WS-Man) out of the box; no agent and no Python is required.
//! PowerShell is the default shell, which Windows already ships.
//!
//! Ports: 5985 (HTTP) / 5986 (HTTPS).
//!
//! Authentication: HTTP Basic over HTTPS, or NTLMv2 (default) over HTTP/HTTPS.
//! This transport maps our [`Credential::Password`] to WinRM password auth;
//! [`Credential::PrivateKey`] is rejected because WinRM does not use SSH keys.

use crate::transport::{CommandOutput, ConnectionConfig, Credential, FileFetch, FilePut, Transport, TransportError, TransportResult, WinrmAuthMethod, WinrmEncryption};
use async_trait::async_trait;
use std::fmt;
use std::path::{Path, PathBuf};
use winrm_rs::{AuthMethod, EncryptionMode, WinrmClient, WinrmConfig, WinrmCredentials};

pub struct WinrmTransport {
    client: Option<WinrmClient>,
    host: String,
    staging_dir: Option<PathBuf>,
}

impl fmt::Debug for WinrmTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WinrmTransport")
            .field("host", &self.host)
            .field("connected", &self.client.is_some())
            .finish()
    }
}

impl WinrmTransport {
    pub fn new() -> Self {
        Self { client: None, host: String::new(), staging_dir: None }
    }
}

impl Default for WinrmTransport {
    fn default() -> Self {
        Self::new()
    }
}

fn password_of(credential: &Credential) -> TransportResult<String> {
    match credential {
        Credential::Password(p) => Ok(p.clone()),
        Credential::PrivateKey { .. } => Err(TransportError::Auth(
            "WinRM does not use SSH keys; provide a Password credential".into(),
        )),
    }
}

#[async_trait]
impl Transport for WinrmTransport {
    fn name(&self) -> &'static str {
        "winrm"
    }

    async fn connect(&mut self, config: ConnectionConfig) -> TransportResult<()> {
        // Require HTTPS by default: refuse plaintext WinRM HTTP (5985) unless
        // the operator explicitly opts in with winrm_require_https = false.
        if config.winrm_require_https && config.port == 5985 {
            return Err(TransportError::Connect(
                "WinRM over plaintext HTTP (port 5985) is disabled by default. \
                 Use port 5986 (HTTPS), or set winrm_require_https=false to allow HTTP (insecure)."
                    .into(),
            ));
        }

        let use_tls = config.port == 5986;
        let mut winrm_config = if use_tls {
            WinrmConfig::https()
        } else {
            WinrmConfig::http()
        };
        winrm_config.port = Some(config.port);

        // Certificate verification: reject invalid certs by default.
        winrm_config.accept_invalid_certs = config.winrm_accept_invalid_certs;

        // Authentication method: Negotiate (Kerberos-preferred) by default.
        winrm_config.auth_method = match config.winrm_auth_method {
            WinrmAuthMethod::Negotiate => AuthMethod::Negotiate,
            WinrmAuthMethod::Ntlm => AuthMethod::Ntlm,
            WinrmAuthMethod::Basic => AuthMethod::Basic,
        };

        // Encryption: Request by default (fail if server downgrades to plaintext).
        winrm_config.encryption = match config.winrm_encryption {
            WinrmEncryption::Request => EncryptionMode::Request,
            WinrmEncryption::Never => EncryptionMode::Never,
        };

        let password = password_of(&config.credential)?;
        let credentials =
            WinrmCredentials::new(&config.username, password, "");

        let client =
            WinrmClient::new(winrm_config, credentials)
                .map_err(|e| TransportError::Connect(format!("build winrm client: {e}")))?;

        self.client = Some(client);
        self.host = config.host;
        self.staging_dir = config.staging_dir.clone();
        Ok(())
    }

    async fn exec_command(&mut self, command: &str) -> TransportResult<CommandOutput> {
        let client = self.client.as_ref().ok_or(TransportError::Closed)?;
        // WinRM's default shell is PowerShell. `run_powershell` handles both
        let output = client
            .run_powershell(&self.host, command)
            .await
            .map_err(|e| TransportError::Exec(format!("winrm exec: {e}")))?;

        Ok(CommandOutput {
            exit_status: Some(output.exit_code),
            stdout: output.stdout,
            stderr: output.stderr,
        })
    }

    async fn put_file(&mut self, transfer: FilePut) -> TransportResult<()> {
        let client = self.client.as_ref().ok_or(TransportError::Closed)?;
        let staging = self
            .staging_dir
            .as_deref()
            .and_then(|d| crate::cloud::staging_dir(Some(d)).ok())
            .unwrap_or_else(|| std::env::temp_dir().join(".remotex-staging"));

        let source_path = crate::cloud::resolve_source(&transfer.source, &staging).await?;
        let was_staged = !matches!(&transfer.source, crate::transport::FileStore::Local { .. });

        // WinRM remote paths must be drive-absolute (e.g. `C:\temp\file.txt`).
        client
            .upload_file(&self.host, Path::new(&source_path), &transfer.remote_path)
            .await
            .map_err(|e| TransportError::Exec(format!("winrm upload: {e}")))?;

        if was_staged {
            let _ = tokio::fs::remove_file(&source_path).await;
        }
        Ok(())
    }

    async fn fetch_file(&mut self, transfer: FileFetch) -> TransportResult<()> {
        let client = self.client.as_ref().ok_or(TransportError::Closed)?;
        let staging = self
            .staging_dir
            .as_deref()
            .and_then(|d| crate::cloud::staging_dir(Some(d)).ok())
            .unwrap_or_else(|| std::env::temp_dir().join(".remotex-staging"));

        let local_path = staging.join(format!("remotex-fetch-{}", transfer.remote_path.replace('/', "_")));

        client
            .download_file(&self.host, &transfer.remote_path, Path::new(&local_path))
            .await
            .map_err(|e| TransportError::Exec(format!("winrm download: {e}")))?;

        match &transfer.destination {
            crate::transport::FileStore::Local { path } => {
                if path != &local_path {
                    std::fs::copy(&local_path, path).map_err(|e| {
                        TransportError::Io(std::io::Error::other(e.to_string()))
                    })?;
                }
            }
            store => {
                crate::cloud::upload_to_destination(&local_path, store).await?;
            }
        }

        let _ = tokio::fs::remove_file(&local_path).await;
        Ok(())
    }

    async fn close(&mut self) -> TransportResult<()> {
        self.client = None;
        self.host.clear();
        Ok(())
    }
}
