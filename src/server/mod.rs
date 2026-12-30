//! HTTP backend + embedded UI for managing inventory, credentials, scripts
//! and task runs.
//!
//! Run with: `REMOTEX_MASTER_KEY=... cargo run -- server`

pub mod app;
pub mod db;
pub mod handlers;
pub mod state;
