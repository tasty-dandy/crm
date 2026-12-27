use std::net::SocketAddr;

use anyhow::Context as _;
use clap::{Parser, Subcommand};
use crm_kernel::auth;
use sqlx::PgPool;
use uuid::Uuid;

#[derive(Parser)]
#[command(name = "crm", about = "CRM modulaire multi-entreprises")]
struct Cli {
    /// Adresse de la base PostgreSQL
    #[arg(long, env = "DATABASE_URL", hide_env_values = true)]
    database_url: String,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Démarre le serveur
    Serve {
        #[arg(long, env = "CRM_LISTEN", default_value = "127.0.0.1:3000")]
        listen: SocketAddr,
    },
    /// Ajoute une entreprise utilisatrice du CRM
    CreateTenant { name: String },
    /// Crée un jeton d'accès pour une entreprise (affiché une seule fois)
    CreateToken { tenant_id: Uuid, label: String },
    /// Désactive un jeton d'accès
    RevokeToken { id: Uuid },
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .with_writer(std::io::stderr)
        .init();

    let cli = Cli::parse();
    let registry = crm_app::registry()?;
    let pool = PgPool::connect(&cli.database_url)
        .await
        .context("connexion à la base impossible")?;
    registry.prepare_database(&pool).await?;

    match cli.command {
        Command::Serve { listen } => {
            let listener = tokio::net::TcpListener::bind(listen).await?;
            tracing::info!(%listen, modules = ?registry.names(), "server started");
            axum::serve(listener, registry.router(pool))
                .with_graceful_shutdown(shutdown())
                .await?;
        }
        Command::CreateTenant { name } => println!("{}", auth::create_tenant(&pool, &name).await?),
        Command::CreateToken { tenant_id, label } => {
            let token = auth::create_token(&pool, tenant_id, &label).await?;
            println!("id     {}\njeton  {}", token.id, token.secret);
        }
        Command::RevokeToken { id } => auth::revoke_token(&pool, id).await?,
    }
    Ok(())
}

/// Resolves on Ctrl-C, or on SIGTERM as sent by container platforms.
async fn shutdown() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let mut terminate = signal(SignalKind::terminate()).expect("signal handler");
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = terminate.recv() => {}
        }
    }
    #[cfg(not(unix))]
    let _ = tokio::signal::ctrl_c().await;
}
