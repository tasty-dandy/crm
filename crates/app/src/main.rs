use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use anyhow::Context as _;
use clap::{Parser, Subcommand};
use crm_kernel::auth::{self, Oidc, OidcConfig};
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
        /// Fichier JSON des services de connexion externes (OpenID Connect)
        #[arg(long, env = "CRM_OIDC_CONFIG")]
        oidc_config: Option<PathBuf>,
    },
    /// Ajoute une entreprise utilisatrice du CRM
    CreateTenant { name: String },
    /// Invite le premier administrateur d'une entreprise
    InviteAdmin { tenant_id: Uuid, email: String },
    /// Crée un jeton d'accès pour une entreprise (affiché une seule fois)
    CreateToken { tenant_id: Uuid, label: String },
    /// Désactive un jeton d'accès
    RevokeToken { tenant_id: Uuid, id: Uuid },
    /// Donne un nouveau mot de passe à une personne et ferme ses sessions
    ResetPassword { email: String },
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
        Command::Serve {
            listen,
            oidc_config,
        } => {
            let config = match oidc_config {
                Some(path) => read_oidc_config(&path)?,
                None => OidcConfig::default(),
            };
            let oidc = Oidc::new(config).context("configuration OpenID Connect invalide")?;
            let listener = tokio::net::TcpListener::bind(listen).await?;
            tracing::info!(%listen, modules = ?registry.names(), "server started");
            axum::serve(listener, registry.router(pool, oidc))
                .with_graceful_shutdown(shutdown())
                .await?;
        }
        Command::CreateTenant { name } => println!("{}", auth::create_tenant(&pool, &name).await?),
        Command::CreateToken { tenant_id, label } => {
            let token = auth::create_token(&pool, tenant_id, &label).await?;
            println!("id     {}\njeton  {}", token.id, token.secret);
        }
        Command::RevokeToken { tenant_id, id } => auth::revoke_token(&pool, tenant_id, id).await?,
        Command::InviteAdmin { tenant_id, email } => {
            let token = auth::invite_administrator(&pool, tenant_id, &email).await?;
            println!("invitation  {token}");
        }
        Command::ResetPassword { email } => {
            println!(
                "mot de passe  {}",
                auth::reset_password(&pool, &email).await?
            );
        }
    }
    Ok(())
}

fn read_oidc_config(path: &Path) -> anyhow::Result<OidcConfig> {
    let describe = || format!("lecture de {}", path.display());
    let text = std::fs::read_to_string(path).with_context(describe)?;
    serde_json::from_str(&text).with_context(describe)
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
