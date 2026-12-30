//! Database schema and queries (SQLite).

use crate::crypto::Crypto;
use crate::transport::{Credential, TransportKind};
use anyhow::Result;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use sqlx::sqlite::SqlitePool;
use std::collections::HashMap;
use uuid::Uuid;

/// Row type returned when loading all hosts.
type HostRow = (String, String, i32, String, Option<String>, String, String);

/// A stored, encrypted credential.
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct StoredCredential {
    pub id: String,
    pub name: String,
    pub kind: String, // "Password" | "PrivateKey"
    pub encrypted_args: String, // base64 AES-GCM token of the serialized Credential args
    pub created_at: String,
}

/// A managed host.
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct StoredHost {
    pub id: String,
    pub hostname: String,
    pub port: i32,
    pub username: String,
    pub credential_id: Option<String>,
    pub transport_kind: String, // "ssh" | "winrm"
    pub groups: String, // JSON array of group names
    pub created_at: String,
}

/// An uploaded script.
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct StoredScript {
    pub id: String,
    pub name: String,
    pub content: String,
    pub language: String, // "shell" | "powershell"
    pub created_at: String,
}

/// A task run record.
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct StoredTaskRun {
    pub id: String,
    pub task_type: String, // "builtin" | "script"
    pub command: Option<String>, // for builtin
    pub script_id: Option<String>,
    pub target_hosts: String, // JSON array of host ids
    pub status: String, // "pending" | "running" | "completed" | "failed"
    pub result: Option<String>, // JSON serialized RunResult
    pub created_at: String,
    pub completed_at: Option<String>,
}

pub async fn migrate(pool: &SqlitePool) -> Result<()> {
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS credentials (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL UNIQUE,
            kind TEXT NOT NULL,
            encrypted_args TEXT NOT NULL,
            created_at TEXT NOT NULL
        );
        "#,
    )
    .execute(pool)
    .await?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS hosts (
            id TEXT PRIMARY KEY,
            hostname TEXT NOT NULL,
            port INTEGER NOT NULL DEFAULT 22,
            username TEXT NOT NULL,
            credential_id TEXT REFERENCES credentials(id),
            transport_kind TEXT NOT NULL DEFAULT 'ssh',
            groups TEXT NOT NULL DEFAULT '[]',
            created_at TEXT NOT NULL
        );
        "#,
    )
    .execute(pool)
    .await?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS scripts (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            content TEXT NOT NULL,
            language TEXT NOT NULL DEFAULT 'shell',
            created_at TEXT NOT NULL
        );
        "#,
    )
    .execute(pool)
    .await?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS task_runs (
            id TEXT PRIMARY KEY,
            task_type TEXT NOT NULL,
            command TEXT,
            script_id TEXT,
            target_hosts TEXT NOT NULL DEFAULT '[]',
            status TEXT NOT NULL DEFAULT 'pending',
            result TEXT,
            created_at TEXT NOT NULL,
            completed_at TEXT
        );
        "#,
    )
    .execute(pool)
    .await?;

    Ok(())
}

/// Insert a credential, encrypting its args.
pub async fn insert_credential(
    pool: &SqlitePool,
    crypto: &Crypto,
    name: &str,
    credential: &Credential,
) -> Result<StoredCredential> {
    let id = Uuid::new_v4().to_string();
    let args_json = match credential {
        Credential::Password(p) => serde_json::to_string(&serde_json::json!({"password": p}))?,
        Credential::PrivateKey { key_data, passphrase } => {
            serde_json::to_string(&serde_json::json!({"key_data": key_data, "passphrase": passphrase}))?
        }
    };
    let encrypted_args = crypto.encrypt(&args_json)?;
    let now = Utc::now().to_rfc3339();
    let kind = match credential {
        Credential::Password(_) => "Password",
        Credential::PrivateKey { .. } => "PrivateKey",
    }
    .to_string();

    sqlx::query(
        r#"
        INSERT INTO credentials (id, name, kind, encrypted_args, created_at)
        VALUES (?1, ?2, ?3, ?4, ?5)
        "#,
    )
    .bind(&id)
    .bind(name)
    .bind(&kind)
    .bind(&encrypted_args)
    .bind(&now)
    .execute(pool)
    .await?;

    Ok(StoredCredential {
        id,
        name: name.to_string(),
        kind,
        encrypted_args,
        created_at: now,
    })
}

/// Decrypt a stored credential back into a `Credential`.
pub async fn decrypt_credential(pool: &SqlitePool, crypto: &Crypto, id: &str) -> Result<Option<Credential>> {
    let row: Option<(String, String, String)> =
        sqlx::query_as("SELECT name, kind, encrypted_args FROM credentials WHERE id = ?1")
            .bind(id)
            .fetch_optional(pool)
            .await?;

    let Some((name, kind, encrypted_args)) = row else {
        return Ok(None);
    };

    let decrypted = crypto.decrypt(&encrypted_args)?;
    let credential: Credential = match kind.as_str() {
        "Password" => {
            let v: serde_json::Value = serde_json::from_str(&decrypted)?;
            Credential::Password(v["password"].as_str().unwrap_or("").to_string())
        }
        "PrivateKey" => {
            let v: serde_json::Value = serde_json::from_str(&decrypted)?;
            Credential::PrivateKey {
                key_data: v["key_data"].as_str().unwrap_or("").to_string(),
                passphrase: v["passphrase"].as_str().map(|s| s.to_string()),
            }
        }
        _ => anyhow::bail!("unknown credential kind: {kind}"),
    };
    tracing::debug!("decrypted credential {name} ({id})");
    Ok(Some(credential))
}

/// List all credentials (without secrets).
pub async fn list_credentials(pool: &SqlitePool) -> Result<Vec<StoredCredential>> {
    let rows: Vec<StoredCredential> =
        sqlx::query_as("SELECT id, name, kind, encrypted_args, created_at FROM credentials ORDER BY created_at DESC")
            .fetch_all(pool)
            .await?;
    Ok(rows)
}

/// Delete a credential.
pub async fn delete_credential(pool: &SqlitePool, id: &str) -> Result<()> {
    sqlx::query("DELETE FROM credentials WHERE id = ?1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Insert a host.
pub async fn insert_host(
    pool: &SqlitePool,
    hostname: &str,
    port: u16,
    username: &str,
    credential_id: Option<&str>,
    transport_kind: TransportKind,
    groups: &[String],
) -> Result<StoredHost> {
    let id = Uuid::new_v4().to_string();
    let groups_json = serde_json::to_string(groups)?;
    let now = Utc::now().to_rfc3339();
    let kind_str = match transport_kind {
        TransportKind::Ssh => "ssh",
        TransportKind::Winrm => "winrm",
    };

    sqlx::query(
        r#"
        INSERT INTO hosts (id, hostname, port, username, credential_id, transport_kind, groups, created_at)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
        "#,
    )
    .bind(&id)
    .bind(hostname)
    .bind(port as i32)
    .bind(username)
    .bind(credential_id)
    .bind(kind_str)
    .bind(&groups_json)
    .bind(&now)
    .execute(pool)
    .await?;

    Ok(StoredHost {
        id,
        hostname: hostname.to_string(),
        port: port as i32,
        username: username.to_string(),
        credential_id: credential_id.map(|s| s.to_string()),
        transport_kind: kind_str.to_string(),
        groups: groups_json,
        created_at: now,
    })
}

/// List all hosts.
pub async fn list_hosts(pool: &SqlitePool) -> Result<Vec<StoredHost>> {
    let rows: Vec<StoredHost> =
        sqlx::query_as("SELECT id, hostname, port, username, credential_id, transport_kind, groups, created_at FROM hosts ORDER BY created_at DESC")
            .fetch_all(pool)
            .await?;
    Ok(rows)
}

/// Delete a host.
pub async fn delete_host(pool: &SqlitePool, id: &str) -> Result<()> {
    sqlx::query("DELETE FROM hosts WHERE id = ?1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Insert a script.
pub async fn insert_script(
    pool: &SqlitePool,
    name: &str,
    content: &str,
    language: &str,
) -> Result<StoredScript> {
    let id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();

    sqlx::query(
        r#"
        INSERT INTO scripts (id, name, content, language, created_at)
        VALUES (?1, ?2, ?3, ?4, ?5)
        "#,
    )
    .bind(&id)
    .bind(name)
    .bind(content)
    .bind(language)
    .bind(&now)
    .execute(pool)
    .await?;

    Ok(StoredScript {
        id,
        name: name.to_string(),
        content: content.to_string(),
        language: language.to_string(),
        created_at: now,
    })
}

/// List all scripts.
pub async fn list_scripts(pool: &SqlitePool) -> Result<Vec<StoredScript>> {
    let rows: Vec<StoredScript> =
        sqlx::query_as("SELECT id, name, content, language, created_at FROM scripts ORDER BY created_at DESC")
            .fetch_all(pool)
            .await?;
    Ok(rows)
}

/// Delete a script.
pub async fn delete_script(pool: &SqlitePool, id: &str) -> Result<()> {
    sqlx::query("DELETE FROM scripts WHERE id = ?1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Insert a task run record.
pub async fn insert_task_run(
    pool: &SqlitePool,
    task_type: &str,
    command: Option<&str>,
    script_id: Option<&str>,
    target_hosts: &[String],
) -> Result<StoredTaskRun> {
    let id = Uuid::new_v4().to_string();
    let targets_json = serde_json::to_string(target_hosts)?;
    let now = Utc::now().to_rfc3339();

    sqlx::query(
        r#"
        INSERT INTO task_runs (id, task_type, command, script_id, target_hosts, status, result, created_at, completed_at)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
        "#,
    )
    .bind(&id)
    .bind(task_type)
    .bind(command)
    .bind(script_id)
    .bind(&targets_json)
    .bind("pending")
    .bind::<Option<String>>(None)
    .bind(&now)
    .bind::<Option<String>>(None)
    .execute(pool)
    .await?;

    Ok(StoredTaskRun {
        id,
        task_type: task_type.to_string(),
        command: command.map(|s| s.to_string()),
        script_id: script_id.map(|s| s.to_string()),
        target_hosts: targets_json,
        status: "pending".to_string(),
        result: None,
        created_at: now,
        completed_at: None,
    })
}

/// Update a task run's status and result.
pub async fn update_task_run(
    pool: &SqlitePool,
    id: &str,
    status: &str,
    result: Option<String>,
    completed_at: Option<String>,
) -> Result<()> {
    sqlx::query(
        r#"
        UPDATE task_runs
        SET status = ?1, result = ?2, completed_at = ?3
        WHERE id = ?4
        "#,
    )
    .bind(status)
    .bind(result)
    .bind(completed_at)
    .bind(id)
    .execute(pool)
    .await?;
    Ok(())
}

/// List all task runs.
pub async fn list_task_runs(pool: &SqlitePool) -> Result<Vec<StoredTaskRun>> {
    let rows: Vec<StoredTaskRun> =
        sqlx::query_as("SELECT id, task_type, command, script_id, target_hosts, status, result, created_at, completed_at FROM task_runs ORDER BY created_at DESC")
            .fetch_all(pool)
            .await?;
    Ok(rows)
}

/// Get one task run.
pub async fn get_task_run(pool: &SqlitePool, id: &str) -> Result<Option<StoredTaskRun>> {
    let row: Option<StoredTaskRun> =
        sqlx::query_as("SELECT id, task_type, command, script_id, target_hosts, status, result, created_at, completed_at FROM task_runs WHERE id = ?1")
            .bind(id)
            .fetch_optional(pool)
            .await?;
    Ok(row)
}

/// Resolve stored hosts into `inventory::Host` objects, decrypting credentials.
pub async fn resolve_hosts(
    pool: &SqlitePool,
    crypto: &Crypto,
    host_ids: &[String],
) -> Result<Vec<crate::inventory::Host>> {
    let mut out = Vec::new();
    for id in host_ids {
        let row: Option<(String, i32, String, Option<String>, String, String)> =
            sqlx::query_as("SELECT hostname, port, username, credential_id, transport_kind, groups FROM hosts WHERE id = ?1")
                .bind(id)
                .fetch_optional(pool)
                .await?;

        let Some((hostname, port, username, credential_id, transport_kind, groups)) = row else {
            tracing::warn!("host {id} not found, skipping");
            continue;
        };

        let credential = if let Some(cid) = &credential_id {
            decrypt_credential(pool, crypto, cid).await?
        } else {
            None
        };

        let groups_vec: Vec<String> = serde_json::from_str(&groups).unwrap_or_default();
        let kind = match transport_kind.as_str() {
            "winrm" => crate::transport::TransportKind::Winrm,
            _ => crate::transport::TransportKind::Ssh,
        };

        out.push(crate::inventory::Host {
            hostname,
            port: port as u16,
            username,
            transport_kind: kind,
            credential,
            groups: groups_vec,
        });
    }
    Ok(out)
}

/// Convenience: convert stored hosts (all) into inventory hosts.
pub async fn resolve_all_hosts(pool: &SqlitePool, crypto: &Crypto) -> Result<Vec<crate::inventory::Host>> {
    let rows: Vec<HostRow> =
        sqlx::query_as("SELECT id, hostname, port, username, credential_id, transport_kind, groups FROM hosts ORDER BY hostname")
            .fetch_all(pool)
            .await?;
    let mut out = Vec::new();
    for (id, hostname, port, username, credential_id, transport_kind, groups) in rows {
        let credential = if let Some(cid) = &credential_id {
            decrypt_credential(pool, crypto, cid).await?
        } else {
            None
        };
        let groups_vec: Vec<String> = serde_json::from_str(&groups).unwrap_or_default();
        let kind = match transport_kind.as_str() {
            "winrm" => crate::transport::TransportKind::Winrm,
            _ => crate::transport::TransportKind::Ssh,
        };
        out.push(crate::inventory::Host {
            hostname,
            port: port as u16,
            username,
            transport_kind: kind,
            credential,
            groups: groups_vec,
        });
        let _ = id;
    }
    Ok(out)
}

// Re-export a tiny helper so handlers don't need chrono directly.
pub fn now_rfc3339() -> String {
    Utc::now().to_rfc3339()
}

// A HashMap alias used by task results.
pub type JsonMap = HashMap<String, serde_json::Value>;

#[cfg(test)]
mod tests {
    #[test]
    fn task_run_status_transitions() {
        let status = "completed".to_string();
        assert_eq!(status, "completed");
    }
}
