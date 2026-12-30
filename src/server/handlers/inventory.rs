//! Inventory (host) management endpoints.

use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::Json,
};
use serde::{Deserialize, Serialize};
use tracing::{error, info};

use crate::transport::TransportKind;
use crate::server::db;
use crate::server::state::AppState;

/// Request body for creating a host.
#[derive(Debug, Deserialize)]
pub struct CreateHostRequest {
    pub hostname: String,
    #[serde(default = "default_port")]
    pub port: u16,
    pub username: String,
    /// Optional id of a stored credential.
    pub credential_id: Option<String>,
    /// "ssh" or "winrm".
    #[serde(default = "default_transport")]
    pub transport_kind: String,
    pub groups: Option<Vec<String>>,
}

fn default_port() -> u16 {
    22
}

fn default_transport() -> String {
    "ssh".to_string()
}

/// Public view of a stored host.
#[derive(Debug, Serialize)]
pub struct HostSummary {
    pub id: String,
    pub hostname: String,
    pub port: u16,
    pub username: String,
    pub credential_id: Option<String>,
    pub transport_kind: String,
    pub groups: Vec<String>,
    pub created_at: String,
}

/// List all managed hosts.
pub async fn list_hosts(
    State(state): State<AppState>,
) -> Result<Json<Vec<HostSummary>>, StatusCode> {
    let rows = db::list_hosts(&state.db).await.map_err(|e| {
        error!("list hosts failed: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;
    let out = rows
        .into_iter()
        .map(|r| HostSummary {
            id: r.id,
            hostname: r.hostname,
            port: r.port as u16,
            username: r.username,
            credential_id: r.credential_id,
            transport_kind: r.transport_kind,
            groups: serde_json::from_str(&r.groups).unwrap_or_default(),
            created_at: r.created_at,
        })
        .collect();
    Ok(Json(out))
}

/// Create a new managed host.
pub async fn create_host(
    State(state): State<AppState>,
    Json(req): Json<CreateHostRequest>,
) -> Result<Json<HostSummary>, StatusCode> {
    let kind = match req.transport_kind.as_str() {
        "winrm" => TransportKind::Winrm,
        _ => TransportKind::Ssh,
    };
    let groups = req.groups.unwrap_or_default();

    let stored = db::insert_host(
        &state.db,
        &req.hostname,
        req.port,
        &req.username,
        req.credential_id.as_deref(),
        kind,
        &groups,
    )
    .await
    .map_err(|e| {
        error!("insert host failed: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    info!("created host {} ({})", stored.hostname, stored.id);
    Ok(Json(HostSummary {
        id: stored.id,
        hostname: stored.hostname,
        port: stored.port as u16,
        username: stored.username,
        credential_id: stored.credential_id,
        transport_kind: stored.transport_kind,
        groups: serde_json::from_str(&stored.groups).unwrap_or_default(),
        created_at: stored.created_at,
    }))
}

/// Delete a managed host.
pub async fn delete_host(
    Path(id): Path<String>,
    State(state): State<AppState>,
) -> Result<StatusCode, StatusCode> {
    db::delete_host(&state.db, &id).await.map_err(|e| {
        error!("delete host {id} failed: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;
    info!("deleted host {id}");
    Ok(StatusCode::NO_CONTENT)
}

/// List all group names across hosts.
pub async fn list_groups(
    State(state): State<AppState>,
) -> Result<Json<Vec<String>>, StatusCode> {
    let rows = db::list_hosts(&state.db).await.map_err(|e| {
        error!("list groups failed: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;
    let mut groups: Vec<String> = rows
        .into_iter()
        .flat_map(|r| serde_json::from_str::<Vec<String>>(&r.groups).unwrap_or_default())
        .collect();
    groups.sort();
    groups.dedup();
    Ok(Json(groups))
}
