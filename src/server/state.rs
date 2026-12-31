//! Shared application state.

use crate::crypto::Crypto;
use sqlx::sqlite::SqlitePool;

/// Shared state for all handlers.
#[derive(Clone)]
pub struct AppState {
    pub db: SqlitePool,
    pub crypto: Crypto,
    /// Directory where uploaded scripts are stored.
    pub scripts_dir: std::path::PathBuf,
    /// Optional bearer token required on every API request. When `None`, the
    /// API is unauthenticated (insecure; local use only).
    pub admin_token: Option<String>,
}

impl AppState {
    pub fn new(
        db: SqlitePool,
        crypto: Crypto,
        scripts_dir: std::path::PathBuf,
        admin_token: Option<String>,
    ) -> Self {
        Self {
            db,
            crypto,
            scripts_dir,
            admin_token,
        }
    }
}
