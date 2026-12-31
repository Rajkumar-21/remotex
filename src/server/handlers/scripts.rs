//! Script management endpoints.

use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::Json,
};
use serde::{Deserialize, Serialize};
use tracing::{error, info};

use crate::server::db;
use crate::server::state::AppState;

/// Request body for creating a script.
#[derive(Debug, Deserialize)]
pub struct CreateScriptRequest {
    pub name: String,
    pub content: String,
    #[serde(default = "default_language")]
    pub language: String,
}

fn default_language() -> String {
    "shell".to_string()
}

/// Public summary of a stored script (content omitted for listing).
#[derive(Debug, Serialize)]
pub struct ScriptSummary {
    pub id: String,
    pub name: String,
    pub language: String,
    pub created_at: String,
}

/// Full script record including content.
#[derive(Debug, Serialize)]
pub struct ScriptDetail {
    pub id: String,
    pub name: String,
    pub content: String,
    pub language: String,
    pub created_at: String,
}

/// List all stored scripts (content decrypted in memory, omitted from list).
pub async fn list(
    State(state): State<AppState>,
) -> Result<Json<Vec<ScriptSummary>>, StatusCode> {
    let rows = db::list_scripts(&state.db, &state.crypto).await.map_err(|e| {
        error!("list scripts failed: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;
    let out = rows
        .into_iter()
        .map(|r| ScriptSummary {
            id: r.id,
            name: r.name,
            language: r.language,
            created_at: r.created_at,
        })
        .collect();
    Ok(Json(out))
}

/// Get a single script including its content (decrypted in memory).
pub async fn get(
    Path(id): Path<String>,
    State(state): State<AppState>,
) -> Result<Json<ScriptDetail>, StatusCode> {
    let row = db::get_script(&state.db, &state.crypto, &id)
        .await
        .map_err(|e| {
            error!("get script failed: {e}");
            StatusCode::INTERNAL_SERVER_ERROR
        })?
        .ok_or(StatusCode::NOT_FOUND)?;
    Ok(Json(ScriptDetail {
        id: row.id,
        name: row.name,
        content: row.content,
        language: row.language,
        created_at: row.created_at,
    }))
}

/// Create a new stored script (content encrypted at rest).
pub async fn create(
    State(state): State<AppState>,
    Json(req): Json<CreateScriptRequest>,
) -> Result<Json<ScriptSummary>, StatusCode> {
    let stored =
        db::insert_script(&state.db, &state.crypto, &req.name, &req.content, &req.language)
            .await
            .map_err(|e| {
                error!("insert script failed: {e}");
                StatusCode::INTERNAL_SERVER_ERROR
            })?;

    info!("created script {} ({})", stored.name, stored.id);
    Ok(Json(ScriptSummary {
        id: stored.id,
        name: stored.name,
        language: stored.language,
        created_at: stored.created_at,
    }))
}

/// Delete a stored script.
pub async fn delete(
    Path(id): Path<String>,
    State(state): State<AppState>,
) -> Result<StatusCode, StatusCode> {
    db::delete_script(&state.db, &id).await.map_err(|e| {
        error!("delete script {id} failed: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;
    info!("deleted script {id}");
    Ok(StatusCode::NO_CONTENT)
}
