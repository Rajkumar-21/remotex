//! Credential management endpoints.
//!
//! Credentials are stored encrypted at rest; only ids/names/kinds are ever
//! returned to the client.

use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::Json,
};
use serde::{Deserialize, Serialize};
use tracing::{error, info};

use crate::transport::Credential;
use crate::server::db;
use crate::server::state::AppState;

/// Request body for creating a credential.
#[derive(Debug, Deserialize)]
pub struct CreateCredentialRequest {
    pub name: String,
    /// "Password" or "PrivateKey".
    pub kind: String,
    /// For Password kind.
    pub password: Option<String>,
    /// For PrivateKey kind.
    pub key_data: Option<String>,
    pub passphrase: Option<String>,
}

/// Public summary of a stored credential (no secrets).
#[derive(Debug, Serialize)]
pub struct CredentialSummary {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub created_at: String,
}

/// List all stored credentials (secrets are never returned).
pub async fn list(
    State(state): State<AppState>,
) -> Result<Json<Vec<CredentialSummary>>, StatusCode> {
    let rows = db::list_credentials(&state.db).await.map_err(|e| {
        error!("list credentials failed: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;
    let out = rows
        .into_iter()
        .map(|r| CredentialSummary {
            id: r.id,
            name: r.name,
            kind: r.kind,
            created_at: r.created_at,
        })
        .collect();
    Ok(Json(out))
}

/// Create a new encrypted credential.
pub async fn create(
    State(state): State<AppState>,
    Json(req): Json<CreateCredentialRequest>,
) -> Result<Json<CredentialSummary>, StatusCode> {
    let credential = match req.kind.as_str() {
        "Password" => {
            let password = req.password.ok_or(StatusCode::BAD_REQUEST)?;
            Credential::Password(password)
        }
        "PrivateKey" => {
            let key_data = req.key_data.ok_or(StatusCode::BAD_REQUEST)?;
            Credential::PrivateKey {
                key_data,
                passphrase: req.passphrase,
            }
        }
        _ => return Err(StatusCode::BAD_REQUEST),
    };

    let stored = db::insert_credential(&state.db, &state.crypto, &req.name, &credential)
        .await
        .map_err(|e| {
            error!("insert credential failed: {e}");
            StatusCode::INTERNAL_SERVER_ERROR
        })?;

    info!("created credential {} ({})", stored.name, stored.id);
    Ok(Json(CredentialSummary {
        id: stored.id,
        name: stored.name,
        kind: stored.kind,
        created_at: stored.created_at,
    }))
}

/// Delete a stored credential.
pub async fn delete(
    Path(id): Path<String>,
    State(state): State<AppState>,
) -> Result<StatusCode, StatusCode> {
    db::delete_credential(&state.db, &id).await.map_err(|e| {
        error!("delete credential {id} failed: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;
    info!("deleted credential {id}");
    Ok(StatusCode::NO_CONTENT)
}
