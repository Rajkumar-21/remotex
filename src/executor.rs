//! Executor: run a command (or playbook task) across an inventory of hosts
//! concurrently, collecting per-host results.

use crate::inventory::Host;
use crate::transport::{FileFetch, FilePut, Transport, TransportError, TransportResult};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;
use tokio::sync::Mutex;

/// Outcome of running against one host.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostResult {
    pub host: String,
    pub transport: String,
    pub success: bool,
    pub exit_status: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub error: Option<String>,
}

/// Aggregated result of a run across many hosts.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunResult {
    pub hosts: HashMap<String, HostResult>,
    pub ok: usize,
    pub failed: usize,
}

impl fmt::Display for RunResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "RunResult: {} ok, {} failed", self.ok, self.failed)
    }
}

/// Run a single command across all hosts in the inventory, up to `concurrency`
/// at a time, returning aggregated per-host results.
///
/// One transport instance is created per host, using each host's own
/// [`TransportKind`], so SSH and WinRM hosts can be mixed in the same inventory
/// and run in parallel.
pub async fn run_command(
    hosts: &[Host],
    command: &str,
    concurrency: usize,
) -> TransportResult<RunResult> {
    let hosts = hosts.to_vec();
    let results: Arc<Mutex<HashMap<String, HostResult>>> = Arc::new(Mutex::new(HashMap::new()));
    let semaphore = Arc::new(tokio::sync::Semaphore::new(concurrency));
    let command = command.to_string();

    let mut handles = vec![];
    for host in hosts {
        let results = results.clone();
        let semaphore = semaphore.clone();
        let command = command.clone();
        let kind = host.transport_kind;

        handles.push(tokio::spawn(async move {
            let _permit = semaphore.acquire().await.unwrap();
            let mut transport: Box<dyn Transport> =
                match crate::transport::make_transport(kind) {
                    Ok(t) => t,
                    Err(e) => {
                        let mut results = results.lock().await;
                        results.insert(
                            host.hostname.clone(),
                            HostResult {
                                host: host.hostname.clone(),
                                transport: kind.to_string(),
                                success: false,
                                exit_status: None,
                                stdout: String::new(),
                                stderr: String::new(),
                                error: Some(e.to_string()),
                            },
                        );
                        return;
                    }
                };

            let result = (async {
                let credential = host
                    .credential
                    .clone()
                    .ok_or_else(|| {
                        TransportError::Auth(format!(
                            "no credential configured for host {}",
                            host.hostname
                        ))
                    })?;
                let config = crate::transport::ConnectionConfig {
                    host: host.hostname.clone(),
                    port: host.port,
                    username: host.username.clone(),
                    credential,
                    ..Default::default()
                };
                transport.connect(config).await?;
                let output = transport.exec_command(&command).await?;
                transport.close().await?;
                Ok::<_, TransportError>(output)
            })
            .await;

            let transport_name = transport.name().to_string();
            let mut results = results.lock().await;
            let entry = match result {
                Ok(output) => HostResult {
                    host: host.hostname.clone(),
                    transport: transport_name,
                    success: true,
                    exit_status: output.exit_status,
                    stdout: String::from_utf8_lossy(&output.stdout).into(),
                    stderr: String::from_utf8_lossy(&output.stderr).into(),
                    error: None,
                },
                Err(e) => HostResult {
                    host: host.hostname.clone(),
                    transport: transport_name,
                    success: false,
                    exit_status: None,
                    stdout: String::new(),
                    stderr: String::new(),
                    error: Some(e.to_string()),
                },
            };
            results.insert(host.hostname.clone(), entry);
        }));
    }

    for handle in handles {
        let _ = handle.await;
    }

    let results = results.lock().await.clone();
    let ok = results.values().filter(|r| r.success).count();
    let failed = results.values().filter(|r| !r.success).count();

    Ok(RunResult { hosts: results, ok, failed })
}

/// Direction of a file transfer against a set of hosts.
#[derive(Clone)]
enum FileDirection {
    Put(FilePut),
    Fetch(FileFetch),
}

/// Run a file put or fetch across all hosts in `hosts`, up to `concurrency` at
/// a time, returning aggregated per-host results. One transport instance is
/// created per host, using each host's own [`TransportKind`], so SSH and WinRM
/// hosts can be mixed in the same inventory.
async fn run_file(
    hosts: &[Host],
    direction: FileDirection,
    concurrency: usize,
) -> TransportResult<RunResult> {
    let hosts = hosts.to_vec();
    let results: Arc<Mutex<HashMap<String, HostResult>>> = Arc::new(Mutex::new(HashMap::new()));
    let semaphore = Arc::new(tokio::sync::Semaphore::new(concurrency));

    let mut handles = vec![];
    for host in hosts {
        let results = results.clone();
        let semaphore = semaphore.clone();
        let direction = direction.clone();
        let kind = host.transport_kind;
        handles.push(tokio::spawn(async move {
            let _permit = semaphore.acquire().await.unwrap();
            let mut transport: Box<dyn Transport> =
                match crate::transport::make_transport(kind) {
                    Ok(t) => t,
                    Err(e) => {
                        let mut results = results.lock().await;
                        results.insert(
                            host.hostname.clone(),
                            HostResult {
                                host: host.hostname.clone(),
                                transport: kind.to_string(),
                                success: false,
                                exit_status: None,
                                stdout: String::new(),
                                stderr: String::new(),
                                error: Some(e.to_string()),
                            },
                        );
                        return;
                    }
                };

            let result = (async {
                let credential = host
                    .credential
                    .clone()
                    .ok_or_else(|| {
                        TransportError::Auth(format!(
                            "no credential configured for host {}",
                            host.hostname
                        ))
                    })?;
                let config = crate::transport::ConnectionConfig {
                    host: host.hostname.clone(),
                    port: host.port,
                    username: host.username.clone(),
                    credential,
                    ..Default::default()
                };
                transport.connect(config).await?;
                match &direction {
                    FileDirection::Put(put) => transport.put_file(put.clone()).await,
                    FileDirection::Fetch(fetch) => transport.fetch_file(fetch.clone()).await,
                }?;
                transport.close().await?;
                Ok::<_, TransportError>(())
            })
            .await;

            let transport_name = transport.name().to_string();
            let mut results = results.lock().await;
            let entry = match result {
                Ok(()) => HostResult {
                    host: host.hostname.clone(),
                    transport: transport_name,
                    success: true,
                    exit_status: None,
                    stdout: String::new(),
                    stderr: String::new(),
                    error: None,
                },
                Err(e) => HostResult {
                    host: host.hostname.clone(),
                    transport: transport_name,
                    success: false,
                    exit_status: None,
                    stdout: String::new(),
                    stderr: String::new(),
                    error: Some(e.to_string()),
                },
            };
            results.insert(host.hostname.clone(), entry);
        }));
    }

    for handle in handles {
        let _ = handle.await;
    }

    let results = results.lock().await.clone();
    let ok = results.values().filter(|r| r.success).count();
    let failed = results.values().filter(|r| !r.success).count();

    Ok(RunResult { hosts: results, ok, failed })
}

/// Put a file on every host in `hosts` (source → remote path), concurrently.
pub async fn run_file_put(
    hosts: &[Host],
    put: &FilePut,
    concurrency: usize,
) -> TransportResult<RunResult> {
    run_file(hosts, FileDirection::Put(put.clone()), concurrency).await
}

/// Fetch a file from every host in `hosts` (remote path → destination),
/// concurrently.
pub async fn run_file_fetch(
    hosts: &[Host],
    fetch: &FileFetch,
    concurrency: usize,
) -> TransportResult<RunResult> {
    run_file(hosts, FileDirection::Fetch(fetch.clone()), concurrency).await
}
