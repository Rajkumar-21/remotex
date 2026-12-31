//! Task execution endpoints: built-in tasks and script runs.

use std::collections::HashMap;
use std::sync::Arc;

use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::Json,
};
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;
use tracing::{error, info, warn};
use uuid::Uuid;

use crate::executor::{run_command, HostResult, RunResult};
use crate::transport::Transport;
use crate::inventory::Host;
use crate::transport::{FilePut, FileStore, TransportKind};
use crate::server::db;
use crate::server::state::AppState;

/// Request to run a built-in task on selected hosts.
#[derive(Debug, Deserialize)]
pub struct RunBuiltinRequest {
    /// "ping" | "disk" | "osinfo".
    pub task_type: String,
    pub target_hosts: Vec<String>,
}

/// Request to run a stored script on selected hosts.
#[derive(Debug, Deserialize)]
pub struct RunScriptRequest {
    pub script_id: String,
    pub target_hosts: Vec<String>,
}

/// Public summary of a task run.
#[derive(Debug, Serialize)]
pub struct TaskRunSummary {
    pub id: String,
    pub task_type: String,
    pub command: Option<String>,
    pub script_id: Option<String>,
    pub target_hosts: Vec<String>,
    pub status: String,
    pub result: Option<String>,
    pub created_at: String,
    pub completed_at: Option<String>,
}

impl From<&db::StoredTaskRun> for TaskRunSummary {
    fn from(r: &db::StoredTaskRun) -> Self {
        Self {
            id: r.id.clone(),
            task_type: r.task_type.clone(),
            command: r.command.clone(),
            script_id: r.script_id.clone(),
            target_hosts: serde_json::from_str(&r.target_hosts).unwrap_or_default(),
            status: r.status.clone(),
            result: r.result.clone(),
            created_at: r.created_at.clone(),
            completed_at: r.completed_at.clone(),
        }
    }
}

/// List all task runs (results decrypted in memory).
pub async fn list_task_runs(
    State(state): State<AppState>,
) -> Result<Json<Vec<TaskRunSummary>>, StatusCode> {
    let rows =
        db::list_task_runs(&state.db, &state.crypto).await.map_err(|e| {
            error!("list task runs failed: {e}");
            StatusCode::INTERNAL_SERVER_ERROR
        })?;
    Ok(Json(rows.into_iter().map(|r| TaskRunSummary::from(&r)).collect()))
}

/// Get one task run (result decrypted in memory).
pub async fn get_task_run(
    Path(id): Path<String>,
    State(state): State<AppState>,
) -> Result<Json<TaskRunSummary>, StatusCode> {
    let row = db::get_task_run(&state.db, &state.crypto, &id)
        .await
        .map_err(|e| {
            error!("get task run failed: {e}");
            StatusCode::INTERNAL_SERVER_ERROR
        })?;
    let r = row.ok_or(StatusCode::NOT_FOUND)?;
    Ok(Json(TaskRunSummary::from(&r)))
}

/// Generate the shell command for a built-in task based on transport kind.
fn builtin_command(task_type: &str, kind: TransportKind) -> String {
    match (task_type, kind) {
        ("ping", TransportKind::Ssh) => "echo \"PONG $(date)\"; hostname; uptime".to_string(),
        ("ping", TransportKind::Winrm) => "echo \"PONG $(Get-Date)\"; $env:COMPUTERNAME".to_string(),
        ("disk", TransportKind::Ssh) => "df -h".to_string(),
        ("disk", TransportKind::Winrm) => {
            "Get-Volume | Select-Object DriveLetter, FileSystemLabel, Size, SizeRemaining, @{N=\\\"UsagePercent\\\";E={[math]::Round(($_.Size - $_.SizeRemaining)/$_.Size*100,2)}} | Format-Table -AutoSize".to_string()
        }
        ("osinfo", TransportKind::Ssh) => {
            "uname -a; echo \"--- OS ---\"; cat /etc/os-release 2>/dev/null; echo \"--- HOSTCTL ---\"; hostnamectl 2>/dev/null || true".to_string()
        }
        ("osinfo", TransportKind::Winrm) => {
            "Get-ComputerInfo | Select-Object WindowsProductName, WindowsVersion, OsHardwareAbstractionLayer, CsTotalPhysicalMemory, CsProcessors, BiosVersion, WindowsSystemSerialNumber | Format-List".to_string()
        }
        (other, _) => format!("echo \"unknown task: {other}\""),
    }
}

/// Run built-in tasks across the resolved hosts, grouped by transport kind so
/// each group gets the command appropriate for its wire protocol.
async fn run_builtin_task(
    task_type: &str,
    hosts: &[Host],
    concurrency: usize,
) -> anyhow::Result<RunResult> {
    let mut by_kind: HashMap<TransportKind, Vec<Host>> = HashMap::new();
    for host in hosts {
        by_kind.entry(host.transport_kind).or_default().push(host.clone());
    }

    let results: Arc<Mutex<HashMap<String, HostResult>>> = Arc::new(Mutex::new(HashMap::new()));
    let mut ok = 0usize;
    let mut failed = 0usize;

    for (kind, group) in by_kind {
        let command = builtin_command(task_type, kind);
        let result = run_command(&group, &command, concurrency).await;
        match result {
            Ok(run) => {
                ok += run.ok;
                failed += run.failed;
                let mut merged = results.lock().await;
                merged.extend(run.hosts);
            }
            Err(e) => {
                warn!("builtin task {task_type} on kind {kind:?} failed entirely: {e}");
                for host in &group {
                    let mut merged = results.lock().await;
                    merged.insert(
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
                }
                failed += group.len();
            }
        }
    }

    let merged = results.lock().await.clone();
    Ok(RunResult {
        hosts: merged,
        ok,
        failed,
    })
}

/// Run a stored script across hosts: put the script to a temp path, execute it,
// capture output, then clean up.
async fn run_script_task(
    script_content: &str,
    hosts: &[Host],
    concurrency: usize,
) -> anyhow::Result<RunResult> {
    let semaphore = Arc::new(tokio::sync::Semaphore::new(concurrency));
    let results: Arc<Mutex<HashMap<String, HostResult>>> = Arc::new(Mutex::new(HashMap::new()));

    let mut handles = vec![];
    for host in hosts {
        let results = results.clone();
        let semaphore = semaphore.clone();
        let content = script_content.to_string();
        let host = host.clone();

        handles.push(tokio::spawn(async move {
            let _permit = semaphore.acquire().await.unwrap();
            let mut transport: Box<dyn Transport> =
                match crate::transport::make_transport(host.transport_kind) {
                    Ok(t) => t,
                    Err(e) => {
                        let mut results = results.lock().await;
                        results.insert(
                            host.hostname.clone(),
                            HostResult {
                                host: host.hostname.clone(),
                                transport: host.transport_kind.to_string(),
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
                    .ok_or_else(|| crate::transport::TransportError::Auth(format!("no credential for host {}", host.hostname)))?;
                let config = crate::transport::ConnectionConfig {
                    host: host.hostname.clone(),
                    port: host.port,
                    username: host.username.clone(),
                    credential,
                    ..Default::default()
                };
                transport.connect(config).await?;

                // Unpredictable per-run remote path to avoid temp-file races on
                // the target (C5). A local NamedTempFile is also created for the
                // upload source; both are cleaned up after execution.
                let suffix = Uuid::new_v4().to_string();
                let (remote_path, runner) = match host.transport_kind {
                    TransportKind::Ssh => (format!("/tmp/remotex-script-{suffix}.sh"), "bash".to_string()),
                    TransportKind::Winrm => (
                        format!("$env:TEMP\\remotex-script-{suffix}.ps1"),
                        "powershell -File".to_string(),
                    ),
                };

                let mut local_tmp = tempfile::NamedTempFile::new()?;
                std::io::Write::write_all(local_tmp.as_file_mut(), content.as_bytes())?;

                let remote_path_for_put = remote_path.clone();
                let command = format!("{runner} {remote_path}");
                let put = FilePut {
                    source: FileStore::Local { path: local_tmp.path().to_path_buf() },
                    remote_path: remote_path_for_put,
                };
                transport.put_file(put).await?;

                let output = transport.exec_command(&command).await?;

                let _ = transport.exec_command(&match host.transport_kind {
                    TransportKind::Ssh => format!("rm -f {remote_path}"),
                    TransportKind::Winrm => format!("Remove-Item -Path {remote_path} -ErrorAction SilentlyContinue"),
                }).await;

                transport.close().await?;

                Ok::<_, crate::transport::TransportError>(output)
            })
            .await;

            let transport_name = host.transport_kind.to_string();
            let mut merged = results.lock().await;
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
            merged.insert(host.hostname.clone(), entry);
        }));
    }

    for handle in handles {
        let _ = handle.await;
    }

    let merged = results.lock().await.clone();
    let ok = merged.values().filter(|r| r.success).count();
    let failed = merged.values().filter(|r| !r.success).count();

    Ok(RunResult { hosts: merged, ok, failed })
}

/// Run a built-in task.
pub async fn run_builtin(
    State(state): State<AppState>,
    Json(req): Json<RunBuiltinRequest>,
) -> Result<Json<TaskRunSummary>, StatusCode> {
    let hosts = db::resolve_hosts(&state.db, &state.crypto, &req.target_hosts)
        .await
        .map_err(|e| {
            error!("resolve hosts failed: {e}");
            StatusCode::INTERNAL_SERVER_ERROR
        })?;

    if hosts.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }

    let record = db::insert_task_run(
        &state.db,
        "builtin",
        Some(&req.task_type),
        None,
        &req.target_hosts,
    )
    .await
    .map_err(|e| {
        error!("insert task run failed: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    let completed_at = Some(crate::server::db::now_rfc3339());
    let result = run_builtin_task(&req.task_type, &hosts, 10).await;

    match result {
        Ok(run) => {
            let result_json = serde_json::to_string(&run).unwrap_or_default();
            let result_json_clone = result_json.clone();
            db::update_task_run(
                &state.db,
                &state.crypto,
                &record.id,
                "completed",
                Some(result_json),
                completed_at.clone(),
            )
            .await
            .map_err(|e| {
                error!("update task run failed: {e}");
                StatusCode::INTERNAL_SERVER_ERROR
            })?;
            info!("builtin task {} run {} done: {} ok, {} failed", req.task_type, record.id, run.ok, run.failed);
            Ok(Json(TaskRunSummary::from(&db::StoredTaskRun {
                id: record.id,
                task_type: record.task_type,
                command: record.command,
                script_id: record.script_id,
                target_hosts: record.target_hosts,
                status: "completed".to_string(),
                result: Some(result_json_clone),
                created_at: record.created_at,
                completed_at,
            })))
        }
        Err(e) => {
            db::update_task_run(
                &state.db,
                &state.crypto,
                &record.id,
                "failed",
                Some(e.to_string()),
                completed_at.clone(),
            )
            .await
            .ok();
            error!("builtin task {} run {} failed: {e}", record.task_type, record.id);
            Err(StatusCode::INTERNAL_SERVER_ERROR)
        }
    }
}

/// Run a stored script.
pub async fn run_script(
    State(state): State<AppState>,
    Json(req): Json<RunScriptRequest>,
) -> Result<Json<TaskRunSummary>, StatusCode> {
    let scripts =
        db::list_scripts(&state.db, &state.crypto).await.map_err(|e| {
            error!("list scripts failed: {e}");
            StatusCode::INTERNAL_SERVER_ERROR
        })?;
    let script = scripts.into_iter().find(|s| s.id == req.script_id).ok_or(StatusCode::NOT_FOUND)?;

    let hosts = db::resolve_hosts(&state.db, &state.crypto, &req.target_hosts)
        .await
        .map_err(|e| {
            error!("resolve hosts failed: {e}");
            StatusCode::INTERNAL_SERVER_ERROR
        })?;

    if hosts.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }

    let record = db::insert_task_run(
        &state.db,
        "script",
        None,
        Some(&req.script_id),
        &req.target_hosts,
    )
    .await
    .map_err(|e| {
        error!("insert task run failed: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    let completed_at = Some(crate::server::db::now_rfc3339());
    let result = run_script_task(&script.content, &hosts, 10).await;

    match result {
        Ok(run) => {
            let result_json = serde_json::to_string(&run).unwrap_or_default();
            let result_json_clone = result_json.clone();
            db::update_task_run(
                &state.db,
                &state.crypto,
                &record.id,
                "completed",
                Some(result_json),
                completed_at.clone(),
            )
            .await
            .map_err(|e| {
                error!("update task run failed: {e}");
                StatusCode::INTERNAL_SERVER_ERROR
            })?;
            info!("script {} run {} done: {} ok, {} failed", script.name, record.id, run.ok, run.failed);
            Ok(Json(TaskRunSummary::from(&db::StoredTaskRun {
                id: record.id,
                task_type: record.task_type,
                command: record.command,
                script_id: record.script_id,
                target_hosts: record.target_hosts,
                status: "completed".to_string(),
                result: Some(result_json_clone),
                created_at: record.created_at,
                completed_at,
            })))
        }
        Err(e) => {
            db::update_task_run(
                &state.db,
                &state.crypto,
                &record.id,
                "failed",
                Some(e.to_string()),
                completed_at.clone(),
            )
            .await
            .ok();
            error!("script run {} failed: {e}", record.id);
            Err(StatusCode::INTERNAL_SERVER_ERROR)
        }
    }
}
