use remotex::{cli::{Cli, Commands}, executor, inventory::Host};
use remotex::transport::{FileFetch, FilePut};
use anyhow::Result;
use clap::Parser;
use tracing_subscriber::{fmt, EnvFilter};

#[tokio::main]
async fn main() -> Result<()> {
    let env_filter = EnvFilter::try_from_default_env().unwrap_or(EnvFilter::new("info"));
    fmt().with_env_filter(env_filter).init();

    let cli = Cli::parse();
    run(cli).await
}

async fn run(cli: Cli) -> Result<()> {
    match cli.command {
        Commands::Exec {
            host,
            port,
            user,
            password,
            key_file,
            transport,
            inventory,
            group,
            command,
            concurrency,
            ssh_known_hosts,
            ssh_no_strict_host_key,
            winrm_allow_http,
            winrm_accept_invalid_certs,
            winrm_ca_cert,
            winrm_auth_method,
            winrm_encryption,
        } => {
            let hosts = match (host.as_deref(), inventory.as_deref(), group.as_deref()) {
                (Some(h), _, _) => {
                    let config = remotex::cli::connection_config(
                        h, port, &user, password, key_file, transport,
                        ssh_known_hosts, ssh_no_strict_host_key,
                        winrm_allow_http, winrm_accept_invalid_certs,
                        winrm_ca_cert, winrm_auth_method, winrm_encryption,
                    )?;
                    vec![Host {
                        hostname: config.host,
                        port: config.port,
                        username: config.username,
                        transport_kind: transport,
                        credential: Some(config.credential),
                        groups: vec![],
                    }]
                }
                (_, Some(path), _) => {
                    let inv = remotex::cli::load_inventory(path)?;
                    match group {
                        Some(g) => inv.hosts_in_group(&g).into_iter().cloned().collect(),
                        None => inv.hosts.clone(),
                    }
                }
                _ => anyhow::bail!("specify --host or --inventory"),
            };

            if hosts.is_empty() {
                anyhow::bail!("no hosts matched");
            }

            let result = executor::run_command(&hosts, &command, concurrency).await?;

            println!("{result}");
            for (hostname, r) in &result.hosts {
                println!("=== {hostname} ({}) ===", r.transport);
                if let Some(e) = &r.error {
                    println!("ERROR: {e}");
                } else {
                    println!("exit_status: {:?}", r.exit_status);
                    if !r.stdout.is_empty() {
                        println!("--- stdout ---");
                        println!("{}", r.stdout);
                    }
                    if !r.stderr.is_empty() {
                        println!("--- stderr ---");
                        println!("{}", r.stderr);
                    }
                }
            }

            if result.failed > 0 {
                anyhow::bail!("{} host(s) failed", result.failed);
            }
            Ok(())
        }
        Commands::FilePut {
            host,
            port,
            user,
            password,
            key_file,
            transport,
            source,
            remote_path,
            ssh_known_hosts,
            ssh_no_strict_host_key,
            winrm_allow_http,
            winrm_accept_invalid_certs,
            winrm_ca_cert,
            winrm_auth_method,
            winrm_encryption,
        } => {
            let config = remotex::cli::connection_config(
                &host, port, &user, password, key_file, transport,
                ssh_known_hosts, ssh_no_strict_host_key,
                winrm_allow_http, winrm_accept_invalid_certs,
                winrm_ca_cert, winrm_auth_method, winrm_encryption,
            )?;
            let source = remotex::cli::parse_file_store(&source)?;
            let put = FilePut { source, remote_path: remote_path.clone() };
            let hosts = vec![Host {
                hostname: config.host,
                port: config.port,
                username: config.username,
                transport_kind: transport,
                credential: Some(config.credential),
                groups: vec![],
            }];

            let result = executor::run_file_put(&hosts, &put, 1).await?;
            for (hostname, r) in &result.hosts {
                println!("=== {hostname} ({}) ===", r.transport);
                if let Some(e) = &r.error {
                    println!("ERROR: {e}");
                } else {
                    println!("put {remote_path} -> ok");
                }
            }
            if result.failed > 0 {
                anyhow::bail!("{} host(s) failed", result.failed);
            }
            Ok(())
        }
        Commands::FileFetch {
            host,
            port,
            user,
            password,
            key_file,
            transport,
            remote_path,
            destination,
            ssh_known_hosts,
            ssh_no_strict_host_key,
            winrm_allow_http,
            winrm_accept_invalid_certs,
            winrm_ca_cert,
            winrm_auth_method,
            winrm_encryption,
        } => {
            let config = remotex::cli::connection_config(
                &host, port, &user, password, key_file, transport,
                ssh_known_hosts, ssh_no_strict_host_key,
                winrm_allow_http, winrm_accept_invalid_certs,
                winrm_ca_cert, winrm_auth_method, winrm_encryption,
            )?;
            let destination = remotex::cli::parse_file_store(&destination)?;
            let fetch = FileFetch { remote_path: remote_path.clone(), destination };
            let hosts = vec![Host {
                hostname: config.host,
                port: config.port,
                username: config.username,
                transport_kind: transport,
                credential: Some(config.credential),
                groups: vec![],
            }];

            let result = executor::run_file_fetch(&hosts, &fetch, 1).await?;
            for (hostname, r) in &result.hosts {
                println!("=== {hostname} ({}) ===", r.transport);
                if let Some(e) = &r.error {
                    println!("ERROR: {e}");
                } else {
                    println!("fetch {remote_path} -> ok");
                }
            }
            if result.failed > 0 {
                anyhow::bail!("{} host(s) failed", result.failed);
            }
            Ok(())
        }
        Commands::Server {
            bind,
            database,
            scripts_dir,
            admin_token,
        } => {
            run_server(bind, database, scripts_dir, admin_token).await
        }
    }
}

async fn run_server(
    bind: String,
    database: String,
    scripts_dir: String,
    admin_token: Option<String>,
) -> Result<()> {
    let crypto = remotex::crypto::Crypto::from_env()?;

    let db_pool = sqlx::sqlite::SqlitePool::connect(&format!("sqlite:{database}")).await?;
    remotex::server::db::migrate(&db_pool).await?;

    std::fs::create_dir_all(&scripts_dir)?;

    let state = remotex::server::state::AppState::new(
        db_pool,
        crypto,
        std::path::PathBuf::from(scripts_dir),
        admin_token,
    );

    let app = remotex::server::app::app(state);

    let listener = tokio::net::TcpListener::bind(&bind).await?;
    tracing::info!("remotex server listening on http://{bind}");
    tracing::info!("open http://{bind}/ in your browser");
    axum::serve(listener, app).await?;

    Ok(())
}
