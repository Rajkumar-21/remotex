# Library Reference

remotex is both a CLI and a Rust library. Add it to your `Cargo.toml`:

```toml
[dependencies]
remotex = { git = "https://github.com/Rajkumar-21/remotex.git" }
```

Or use a path dependency if you have a local copy.

## Run a command across hosts

```rust
use remotex::{executor, inventory::Host, transport::{Credential, TransportKind}};

let hosts = vec![Host {
    hostname: "linux01.example.com".into(),
    port: 22,
    username: "root".into(),
    transport_kind: TransportKind::Ssh,
    credential: Some(Credential::PrivateKey {
        key_data: std::fs::read_to_string("~/.ssh/id_ed25519")?,
        passphrase: None,
    }),
    groups: vec!["linux".into()],
}];

let result = executor::run_command(&hosts, "uptime", 10).await?;
for (hostname, r) in &result.hosts {
    println!("{hostname}: ok={} stdout={:?}", r.success, r.stdout);
}
```

## Core types

| Module | Key types | Purpose |
|---|---|---|
| `transport` | `Transport`, `ConnectionConfig`, `Credential`, `FileStore`, `FilePut`, `FileFetch`, `CommandOutput`, `TransportError` | Connection abstraction |
| `inventory` | `Host`, `Inventory` | Host list + groups |
| `executor` | `run_command`, `run_file_put`, `run_file_fetch`, `HostResult`, `RunResult` | Concurrent execution |
| `crypto` | `Crypto` | AES-256-GCM field-level encryption |
| `server` | `AppState`, `db`, `handlers`, `state` | Axum web backend + UI |

## Transport trait

Implement `Transport` to add a new connection backend:

```rust
use remotex::transport::{Transport, ConnectionConfig, TransportResult, CommandOutput, FilePut, FileFetch};

#[async_trait]
impl Transport for MyTransport {
    fn name(&self) -> &'static str { "mytransport" }
    async fn connect(&mut self, config: ConnectionConfig) -> TransportResult<()> { /* ... */ }
    async fn exec_command(&mut self, command: &str) -> TransportResult<CommandOutput> { /* ... */ }
    async fn put_file(&mut self, transfer: FilePut) -> TransportResult<()> { /* ... */ }
    async fn fetch_file(&mut self, transfer: FileFetch) -> TransportResult<()> { /* ... */ }
    async fn close(&mut self) -> TransportResult<()> { /* ... */ }
}
```

## Credentials

```rust
use remotex::transport::Credential;

// Password (WinRM)
let cred = Credential::Password("SuperSecret123!".into());

// Private key (SSH)
let cred = Credential::PrivateKey {
    key_data: std::fs::read_to_string("~/.ssh/id_ed25519")?,
    passphrase: None,
};
```

## Encryption (Crypto)

```rust
use remotex::crypto::Crypto;
std::env::set_var("REMOTEX_MASTER_KEY", &base64_key);

let crypto = Crypto::from_env()?;
let token = crypto.encrypt("super-secret-password")?;
let plaintext = crypto.decrypt(&token)?;
```

Each encryption uses a random nonce, so identical plaintexts produce different tokens.

## File stores

```rust
use remotex::transport::FileStore;
use std::path::PathBuf;

// Local file
let local = FileStore::Local { path: PathBuf::from("./report.txt") };

// Azure Blob
let blob = FileStore::AzureBlob {
    container: "mycontainer".into(),
    blob: "report.txt".into(),
    sas_token: Some("?sig=...".into()),
    account_name: Some("myaccount".into()),
};

// AWS S3
let s3 = FileStore::Awss3 {
    bucket: "mybucket".into(),
    key: "report.txt".into(),
    region: Some("us-east-1".into()),
    presigned_url: None,
};
```

## Running the server programmatically

```rust
use remotex::server::{app::app, state::AppState};
use remotex::crypto::Crypto;
use sqlx::sqlite::SqlitePool;

let crypto = Crypto::from_env()?;
let db = SqlitePool::connect("sqlite:remotex.db").await?;
remotex::server::db::migrate(&db).await?;
std::fs::create_dir_all("scripts")?;

let state = AppState::new(db, crypto, PathBuf::from("scripts"));
let axum_app = app(state);

let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await?;
axum::serve(listener, axum_app).await?;
```

## Next steps

- [CLI Reference](cli-reference.md) — the `remotex` binary
- [Inventory](inventory.md) — YAML inventory format
- [Transports](transports.md) — SSH and WinRM internals
- [API docs](https://docs.rs/remotex/latest/remotex/) — generated Rust docs
