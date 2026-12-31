//! SSH transport for Linux/Unix targets.
//!
//! The control node wraps the system `ssh` client to run commands on the
//! target. The target runs only a standard SSH daemon (already present on
//! virtually all Linux/Unix hosts). **No agent, no Python, and no runtime is
//! installed on the target.**
//!
//! Authentication:
//!   - private key: written to a temp file and passed via `ssh -i`
//!   - password: `ssh` cannot take a password on the command line; this
//!     transport returns a clear error directing the user to key-based auth
//!     (or to install `sshpass`).

use crate::transport::{CommandOutput, ConnectionConfig, Credential, FileFetch, FilePut, Transport, TransportError, TransportResult};
use async_trait::async_trait;
use std::fmt;
use std::io::Write as _;
use std::path::PathBuf;
use tokio::process::Command;

pub struct SshTransport {
    config: Option<ConnectionConfig>,
}

impl fmt::Debug for SshTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SshTransport")
            .field("connected", &self.config.is_some())
            .finish()
    }
}

impl SshTransport {
    pub fn new() -> Self {
        Self { config: None }
    }
}

impl Default for SshTransport {
    fn default() -> Self {
        Self::new()
    }
}

/// Default path for the SSH known_hosts file when none is configured.
fn default_known_hosts() -> PathBuf {
    if let Ok(home) = std::env::var("HOME") {
        PathBuf::from(home).join(".ssh").join("remotex_known_hosts")
    } else {
        PathBuf::from("/remotex_known_hosts")
    }
}

/// Common flags for every `ssh`/`scp` invocation to the target.
fn ssh_base_cmd(config: &ConnectionConfig) -> Command {
    let mut cmd = Command::new("ssh");
    cmd.arg("-o").arg("BatchMode=yes");

    if config.ssh_strict_host_key_checking {
        let known_hosts = match &config.ssh_known_hosts {
            Some(p) => p.clone(),
            None => default_known_hosts(),
        };
        cmd.arg("-o").arg("StrictHostKeyChecking=yes");
        cmd.arg("-o").arg(format!("UserKnownHostsFile={}", known_hosts.display()));
    } else {
        // Insecure: accept any host key. Intended for lab / test only.
        cmd.arg("-o").arg("StrictHostKeyChecking=accept-new");
        cmd.arg("-o").arg("UserKnownHostsFile=/dev/null");
    }

    cmd.arg("-o").arg(format!("ConnectTimeout={}", config.connect_timeout_secs));
    cmd.arg("-p").arg(config.port.to_string());
    cmd
}

/// Build an `ssh` command with the private key and target, ready for
/// `exec_command`.
fn ssh_args(config: &ConnectionConfig, command: &str) -> TransportResult<(Command, Option<tempfile::NamedTempFile>)> {
    let mut cmd = ssh_base_cmd(config);

    let key_file = match &config.credential {
        // `ssh` has no command-line password option. Require key-based auth
        // (or sshpass).
        Credential::Password(_) => {
            return Err(TransportError::Auth(
                "password auth over SSH is not supported directly by the `ssh` \
                 binary; use key-based authentication (PrivateKey) or install sshpass"
                    .into(),
            ));
        }
        Credential::PrivateKey { key_data, passphrase } => {
            if passphrase.is_some() {
                return Err(TransportError::Auth(
                    "encrypted private keys (passphrase) not yet supported; use an unencrypted key"
                        .into(),
                ));
            }
            let mut tf = tempfile::Builder::new()
                .prefix("remotex_key_")
                .tempfile()
                .map_err(|e| TransportError::Auth(format!("create key temp file: {e}")))?;
            tf.write_all(key_data.as_bytes())
                .map_err(|e| TransportError::Auth(format!("write key temp file: {e}")))?;
            // `.arg()` clones the path into the command, so we can move `tf` out
            // afterward; keeping `tf` alive (via the returned guard) keeps the
            // temp file on disk for the duration of the ssh command.
            cmd.arg("-i").arg(tf.path());
            Some(tf)
        }
    };

    cmd.arg(format!("{}@{}", config.username, config.host));
    cmd.arg(command);

    Ok((cmd, key_file))
}

/// Build an `scp` command that transfers one file between the control node and
/// the target. When `put` is true, `local_arg` → `remote_arg`; otherwise
/// `remote_arg` → `local_arg`.
fn scp_args(
    config: &ConnectionConfig,
    put: bool,
    local_arg: &str,
    remote_arg: &str,
) -> TransportResult<(Command, Option<tempfile::NamedTempFile>)> {
    let mut cmd = ssh_base_cmd(config);

    let key_file = match &config.credential {
        Credential::Password(_) => {
            return Err(TransportError::Auth(
                "password auth over SSH is not supported directly by the `ssh` \
                 binary; use key-based authentication (PrivateKey) or install sshpass"
                    .into(),
            ));
        }
        Credential::PrivateKey { key_data, passphrase } => {
            if passphrase.is_some() {
                return Err(TransportError::Auth(
                    "encrypted private keys (passphrase) not yet supported; use an unencrypted key"
                        .into(),
                ));
            }
            let mut tf = tempfile::Builder::new()
                .prefix("remotex_key_")
                .tempfile()
                .map_err(|e| TransportError::Auth(format!("create key temp file: {e}")))?;
            tf.write_all(key_data.as_bytes())
                .map_err(|e| TransportError::Auth(format!("write key temp file: {e}")))?;
            cmd.arg("-i").arg(tf.path());
            Some(tf)
        }
    };

    let target = format!("{}@{}", config.username, config.host);
    if put {
        // local → remote
        cmd.arg(local_arg).arg(format!("{target}:{remote_arg}"));
    } else {
        // remote → local
        cmd.arg(format!("{target}:{remote_arg}")).arg(local_arg);
    }

    Ok((cmd, key_file))
}

/// Run `scp` and translate its result into a transport outcome.
async fn run_scp(mut cmd: Command, _key_guard: Option<tempfile::NamedTempFile>) -> TransportResult<()> {
    // Hold the temp key file alive for the duration of the command.
    let _key_guard = _key_guard;

    let output = cmd
        .output()
        .await
        .map_err(|e| TransportError::Exec(format!("spawn scp: {e}")))?;

    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(TransportError::Exec(format!("scp failed: {stderr}")))
    }
}

#[async_trait]
impl Transport for SshTransport {
    fn name(&self) -> &'static str {
        "ssh"
    }

    async fn connect(&mut self, config: ConnectionConfig) -> TransportResult<()> {
        // ssh is stateless per-command; "connect" validates + stores config.
        // A real connection test (ssh -O check) could be added here.
        self.config = Some(config);
        Ok(())
    }

    async fn exec_command(&mut self, command: &str) -> TransportResult<CommandOutput> {
        let config = self.config.as_ref().ok_or(TransportError::Closed)?;
        let (mut cmd, _key_file) = ssh_args(config, command)?;
        // Hold the temp key file alive for the duration of the command.
        let _key_guard = _key_file;

        let output = cmd
            .output()
            .await
            .map_err(|e| TransportError::Exec(format!("spawn ssh: {e}")))?;

        Ok(CommandOutput {
            exit_status: output.status.code(),
            stdout: output.stdout,
            stderr: output.stderr,
        })
    }

    async fn put_file(&mut self, transfer: FilePut) -> TransportResult<()> {
        let config = self.config.as_ref().ok_or(TransportError::Closed)?;
        let staging = config
            .staging_dir
            .as_deref()
            .and_then(|d| crate::cloud::staging_dir(Some(d)).ok())
            .unwrap_or_else(|| std::env::temp_dir().join(".remotex-staging"));

        let source_path = crate::cloud::resolve_source(&transfer.source, &staging).await?;
        let was_staged = !matches!(&transfer.source, crate::transport::FileStore::Local { .. });

        let (cmd, key_guard) = scp_args(config, true, source_path.to_str().unwrap(), &transfer.remote_path)?;
        run_scp(cmd, key_guard).await?;

        // Clean up a cloud-staged file once it has reached the remote host.
        if was_staged {
            let _ = tokio::fs::remove_file(&source_path).await;
        }
        Ok(())
    }

    async fn fetch_file(&mut self, transfer: FileFetch) -> TransportResult<()> {
        let config = self.config.as_ref().ok_or(TransportError::Closed)?;
        let staging = config
            .staging_dir
            .as_deref()
            .and_then(|d| crate::cloud::staging_dir(Some(d)).ok())
            .unwrap_or_else(|| std::env::temp_dir().join(".remotex-staging"));

        // Fetch lands on the control node's staging dir first.
        let local_path = staging.join(format!("remotex-fetch-{}", transfer.remote_path.replace('/', "_")));

        let (cmd, key_guard) =
            scp_args(config, false, local_path.to_str().unwrap(), &transfer.remote_path)?;
        run_scp(cmd, key_guard).await?;

        // If the destination is a cloud store, push the staged file up and
        // remove the local copy.
        match &transfer.destination {
            crate::transport::FileStore::Local { path } => {
                if path != &local_path {
                    std::fs::copy(&local_path, path)
                        .map_err(|e| TransportError::Io(std::io::Error::other(e.to_string())))?;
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
        self.config = None;
        Ok(())
    }
}
