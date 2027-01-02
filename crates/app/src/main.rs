use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use anyhow::Context as _;
use axum::http::HeaderName;
use clap::{Parser, Subcommand};
use crm_kernel::auth::{self, Oidc, OidcConfig, ReportTool};
use crm_kernel::backups::{self, Outcome, StorageLogin};
use crm_kernel::culture::Culture;
use crm_kernel::services::{Secret, Url};
use crm_kernel::{Db, SecretKey};
use sqlx::PgPool;
use uuid::Uuid;

#[derive(Parser)]
#[command(name = "crm", about = "CRM modulaire multi-entreprises")]
struct Cli {
    /// Adresse de la base PostgreSQL
    #[arg(long, env = "DATABASE_URL", hide_env_values = true)]
    database_url: String,
    /// Clé qui chiffre les secrets enregistrés : 64 caractères hexadécimaux
    #[arg(long, env = "CRM_SECRET_KEY", hide_env_values = true, global = true)]
    secret_key: Option<String>,
    #[command(subcommand)]
    command: Command,
}

/// Superset, l'outil où l'on crée des rapports. Sans ces réglages, le CRM s'en passe.
#[derive(clap::Args)]
struct Reports {
    /// Adresse publique de Superset, par exemple https://rapports.exemple.fr
    #[arg(long, env = "CRM_REPORTS_URL", value_parser = url_if_any,
          requires = "reports_secret")]
    reports_url: Option<OptionalUrl>,
    /// Adresse de Superset sur le réseau du serveur
    #[arg(
        long,
        env = "CRM_REPORTS_INTERNAL_URL",
        default_value = "http://superset:8088"
    )]
    reports_internal_url: Url,
    /// Secret partagé avec Superset : 32 caractères au moins
    #[arg(long, env = "CRM_REPORTS_SECRET", hide_env_values = true)]
    reports_secret: Option<String>,
}

/// Empty is the same as nothing: a file for Docker Compose always has all the variables.
#[derive(Clone)]
struct OptionalUrl(Option<Url>);

fn url_if_any(text: &str) -> Result<OptionalUrl, String> {
    match text.trim() {
        "" => Ok(OptionalUrl(None)),
        text => text
            .parse()
            .map(|url| OptionalUrl(Some(url)))
            .map_err(|error: <Url as std::str::FromStr>::Err| error.to_string()),
    }
}

impl Reports {
    fn tool(&self) -> anyhow::Result<Option<ReportTool>> {
        let Some(OptionalUrl(Some(url))) = &self.reports_url else {
            return Ok(None);
        };
        let secret = self.reports_secret.clone().unwrap_or_default();
        let tool = ReportTool::new(url.clone(), self.reports_internal_url.clone(), secret);
        Ok(Some(tool.context("CRM_REPORTS_SECRET invalide")?))
    }
}

#[derive(Subcommand)]
enum Command {
    /// Démarre le serveur
    Serve {
        #[arg(long, env = "CRM_LISTEN", default_value = "127.0.0.1:3000")]
        listen: SocketAddr,
        /// Adresse publique du CRM, par exemple https://crm.exemple.fr.
        /// Active la connexion OpenID Connect, avec CRM_SECRET_KEY
        #[arg(long, env = "CRM_PUBLIC_URL")]
        public_url: Option<String>,
        /// Autorise les services de connexion situés sur le réseau interne
        #[arg(long, env = "CRM_OIDC_ALLOW_PRIVATE_NETWORK")]
        oidc_allow_private_network: bool,
        /// Autorise les registres de services en Rust situés sur le réseau interne
        #[arg(long, env = "CRM_REGISTRY_ALLOW_PRIVATE_NETWORK")]
        registry_allow_private_network: bool,
        /// Adresse qui remplace celle de DeepL, pour les essais
        #[arg(long, env = "CRM_TRANSLATION_URL")]
        translation_url: Option<Url>,
        /// Adresse qui remplace celle du service public des adresses (Géoplateforme de l'IGN),
        /// pour une installation qui a le sien
        #[arg(
            long,
            env = "CRM_ADDRESS_URL",
            default_value = "https://data.geopf.fr/geocodage"
        )]
        address_url: Url,
        /// En-tête où le proxy placé devant le CRM écrit l'adresse du visiteur,
        /// par exemple CF-Connecting-IP. À ne régler que derrière un proxy
        #[arg(long, env = "CRM_CLIENT_ADDRESS_HEADER")]
        client_address_header: Option<HeaderName>,
        /// Dossier des sauvegardes des bases
        #[arg(long, env = "CRM_BACKUPS", default_value = "backups")]
        backups: PathBuf,
        /// Dossier des fichiers déposés dans les fiches
        #[arg(long, env = "CRM_FILES", default_value = "files")]
        files: PathBuf,
        /// Nombre maximum de connexions à un même serveur PostgreSQL. À garder sous
        /// son max_connections, 100 par défaut
        #[arg(long, env = "CRM_CONNECTIONS", default_value_t = 50,
              value_parser = clap::value_parser!(u32).range(20..))]
        connections: u32,
        /// Nombre maximum d'appels par minute qu'une entreprise peut permettre à
        /// chacune de ses connexions API
        #[arg(long, env = "CRM_API_CALLS", default_value_t = 600,
              value_parser = clap::value_parser!(u32).range(1..=1_000_000))]
        api_calls: u32,
        #[command(flatten)]
        reports: Reports,
    },
    /// Remet le CRM entier sur une machine neuve, à partir du second emplacement des
    /// sauvegardes. À lancer quand le CRM est arrêté. Peut être relancé : une base déjà là
    /// n'est jamais touchée
    Rebuild {
        /// Adresse du stockage, par exemple https://s3.exemple.eu
        #[arg(long)]
        storage: Url,
        /// Espace où sont les sauvegardes
        #[arg(long)]
        bucket: String,
        #[arg(long)]
        region: String,
        /// Identifiant de la clé du stockage
        #[arg(long)]
        key_id: String,
        /// Secret de cette clé
        #[arg(long, env = "CRM_STORAGE_SECRET", hide_env_values = true)]
        storage_secret: String,
        /// Autorise un stockage situé sur le réseau interne
        #[arg(long)]
        allow_private_network: bool,
        /// Continue même si CRM_SECRET_KEY n'est pas la clé d'avant, parce qu'elle est perdue.
        /// Dit ensuite ce qu'il faut saisir de nouveau
        #[arg(long)]
        secret_key_lost: bool,
        /// Dossier des sauvegardes des bases
        #[arg(long, env = "CRM_BACKUPS", default_value = "backups")]
        backups: PathBuf,
        /// Dossier des fichiers déposés dans les fiches
        #[arg(long, env = "CRM_FILES", default_value = "files")]
        files: PathBuf,
        #[command(flatten)]
        reports: Reports,
    },
    /// Ajoute une entreprise utilisatrice du CRM
    CreateTenant {
        name: String,
        /// Nom court dans l'adresse, par exemple « norelia ». Tiré du nom si absent
        #[arg(long)]
        slug: Option<String>,
        /// Langue et usages de référence, par exemple fr-FR ou en-GB
        #[arg(long, default_value = "fr-FR")]
        culture: Culture,
    },
    /// Montre où en est la base de chaque entreprise après une nouvelle version du CRM
    ListTenants,
    /// Met à jour la base des entreprises qui ne le sont pas, sans redémarrer le CRM
    UpgradeTenants {
        /// Une seule entreprise
        tenant_id: Option<Uuid>,
    },
    /// Change le nom court d'une entreprise. L'ancienne adresse mène à la nouvelle
    SetSlug { tenant_id: Uuid, slug: String },
    /// Règle le nom de domaine commun aux entreprises, sans vérifier qu'il mène au CRM.
    /// Vide, il remet les entreprises à /nom-court
    SetHost { host: String },
    /// Invite le premier administrateur d'une entreprise
    InviteAdmin { tenant_id: Uuid, email: String },
    /// Crée un jeton d'accès pour une entreprise (affiché une seule fois)
    CreateToken { tenant_id: Uuid, label: String },
    /// Désactive un jeton d'accès
    RevokeToken { tenant_id: Uuid, id: Uuid },
    /// Permet à une personne d'administrer le CRM : serveurs, comptes clients, adresse du site
    AllowAdministration {
        email: String,
        /// Retire ce droit
        #[arg(long)]
        revoke: bool,
    },
    /// Donne un nouveau mot de passe à une personne et ferme ses sessions
    ResetPassword { email: String },
    /// Retire le code de connexion d'une personne qui a perdu son téléphone, et ferme ses sessions
    RemoveCode { email: String },
}

fn main() -> anyhow::Result<ExitCode> {
    // Before anything is read or connected: this process runs the script of a
    // tenant, started by the CRM itself.
    if std::env::args_os()
        .nth(1)
        .is_some_and(|command| command == crm_scripts::COMMAND)
    {
        return Ok(crm_scripts::run_apart());
    }
    start()?;
    Ok(ExitCode::SUCCESS)
}

#[tokio::main]
async fn start() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .with_writer(std::io::stderr)
        .init();

    let cli = Cli::parse();
    let mut registry = crm_app::registry()?;
    if let Command::Serve { reports, .. } | Command::Rebuild { reports, .. } = &cli.command
        && let Some(tool) = reports.tool()?
    {
        registry = registry.with_report_tool(tool);
    }
    if let Command::Serve {
        backups,
        files,
        connections,
        api_calls,
        ..
    } = &cli.command
    {
        registry = registry
            .with_backups(backups.clone())
            .with_files(files.clone())
            .with_connections(*connections)
            .with_calls(*api_calls);
    }
    let pool = PgPool::connect(&cli.database_url)
        .await
        .context("connexion à la base impossible")?;
    let secret_key = (cli.secret_key.as_deref().map(SecretKey::new).transpose())
        .context("CRM_SECRET_KEY invalide")?;
    if let Command::Rebuild {
        storage,
        bucket,
        region,
        key_id,
        storage_secret,
        allow_private_network,
        secret_key_lost,
        backups,
        files,
        reports: _,
    } = cli.command
    {
        let login = StorageLogin {
            address: storage,
            bucket,
            region,
            key_id,
            secret: Secret::new("storage_secret", &storage_secret)?,
        };
        let registry = registry.with_backups(backups).with_files(files);
        let choices = backups::Choices {
            private_network: allow_private_network,
            key_lost: secret_key_lost,
        };
        let done = backups::rebuild(&registry, pool, secret_key, &login, choices).await?;
        let failed = show_rebuilt(&done.tenants);
        show_key(&done);
        anyhow::ensure!(
            failed == 0,
            "entreprises qui ne sont pas revenues : {failed}"
        );
        return Ok(());
    }
    let db = registry.open(pool, secret_key.clone()).await?;

    match cli.command {
        Command::Serve {
            listen,
            public_url,
            oidc_allow_private_network,
            registry_allow_private_network,
            translation_url,
            address_url,
            client_address_header,
            backups: _,
            files: _,
            connections: _,
            api_calls: _,
            reports: _,
        } => {
            let oidc = match public_url {
                Some(public_url) => Oidc::new(OidcConfig {
                    public_url,
                    secret_key: secret_key.context("CRM_PUBLIC_URL demande CRM_SECRET_KEY")?,
                    allow_private_network: oidc_allow_private_network,
                })
                .context("configuration OpenID Connect invalide")?,
                None => Oidc::disabled(),
            };
            let oidc = match translation_url {
                Some(url) => oidc.translating_at(url),
                None => oidc,
            };
            let oidc = oidc
                .finding_addresses_at(address_url)
                .reading_private_registries(registry_allow_private_network);
            let listener = tokio::net::TcpListener::bind(listen).await?;
            tracing::info!(%listen, modules = ?registry.names(), "server started");
            let oidc = Arc::new(oidc);
            let events = registry.dispatcher(db.clone()).calling(&oidc).start();
            let creations = tokio::spawn(auth::keep_finishing_creations(db.clone()));
            let updates = tokio::spawn(crm_kernel::keep_finishing_updates(db.clone()));
            let deletions = tokio::spawn(crm_kernel::keep_finishing_deletions(db.clone()));
            let branches =
                tokio::spawn(crm_kernel::keep_sending_branches(db.clone(), oidc.clone()));
            let host = tokio::spawn(auth::keep_checking_host(db.clone(), oidc.clone()));
            let measures = tokio::spawn(auth::keep_measuring(db.clone()));
            let emails = tokio::spawn(crm_kernel::emails::keep_sending_emails(
                db.clone(),
                oidc.clone(),
            ));
            let nights = tokio::spawn(backups::keep_backing_up(db.clone(), oidc.clone()));
            let snowflake = tokio::spawn(crm_feed::keep_sending_to_snowflake(
                db.clone(),
                oidc.caller(),
            ));
            let retention = tokio::spawn(crm_kernel::retention::keep_retiring(db.clone()));
            let report_tool = tokio::spawn(backups::keep_report_tool_ready(db.clone()));
            let files = tokio::spawn(crm_kernel::files::keep_sweeping(db.clone()));
            let router = crm_app::router(&registry, db, oidc);
            let router = auth::with_client_address(router, client_address_header);
            let service = router.into_make_service_with_connect_info::<SocketAddr>();
            axum::serve(listener, service)
                .with_graceful_shutdown(shutdown())
                .await?;
            // Half-way, the next program takes over.
            creations.abort();
            updates.abort();
            deletions.abort();
            branches.abort();
            host.abort();
            measures.abort();
            emails.abort();
            nights.abort();
            snowflake.abort();
            retention.abort();
            report_tool.abort();
            files.abort();
            events.stop().await;
        }
        Command::Rebuild { .. } => unreachable!("done before the database is opened"),
        Command::CreateTenant {
            name,
            slug,
            culture,
        } => {
            let tenant = auth::create_tenant(&db, &name, slug.as_deref(), culture).await?;
            println!("id       {}\nadresse  /{}", tenant.id, tenant.slug);
        }
        Command::ListTenants => {
            show_tenants(&db, None).await?;
        }
        Command::UpgradeTenants { tenant_id } => {
            crm_kernel::upgrade_tenants(&db, tenant_id).await?;
            let late = show_tenants(&db, tenant_id).await?;
            anyhow::ensure!(late == 0, "entreprises qui ne sont pas à jour : {late}");
        }
        Command::SetSlug { tenant_id, slug } => auth::set_slug(&db, tenant_id, &slug).await?,
        Command::SetHost { host } => auth::set_host(&db, &host).await?,
        Command::CreateToken { tenant_id, label } => {
            let token = auth::create_token(&db, tenant_id, &label).await?;
            println!("id     {}\njeton  {}", token.id, token.secret);
        }
        Command::RevokeToken { tenant_id, id } => auth::revoke_token(&db, tenant_id, id).await?,
        Command::InviteAdmin { tenant_id, email } => {
            let token = auth::invite_administrator(&db, tenant_id, &email).await?;
            println!("jeton    {token}\nadresse  /invitation#{token}");
        }
        Command::AllowAdministration { email, revoke } => {
            auth::set_crm_administrator(&db, &email, !revoke).await?;
        }
        Command::RemoveCode { email } => {
            auth::remove_code(&db, &email).await?;
            println!("code retiré");
        }
        Command::ResetPassword { email } => {
            println!("mot de passe  {}", auth::reset_password(&db, &email).await?);
        }
    }
    Ok(())
}

fn show_key(done: &backups::Done) {
    if done.unchecked_key {
        println!(
            "\nCRM_SECRET_KEY n'a pas pu être vérifiée : la sauvegarde ne contient aucun secret."
        );
    }
    if !done.lost.is_empty() {
        println!("\nÀ saisir de nouveau, car illisible avec cette CRM_SECRET_KEY :");
        for lost in &done.lost {
            println!("  - {lost}");
        }
    }
}

/// Returns how many did not come back.
fn show_rebuilt(rebuilt: &[backups::Rebuilt]) -> usize {
    for tenant in rebuilt {
        let outcome = match &tenant.outcome {
            Outcome::Restored(at) => {
                format!("remise comme le {} (UTC)", at.format("%d/%m/%Y à %H:%M"))
            }
            Outcome::StillThere => "déjà là, rien n'a changé".to_owned(),
            Outcome::CopyLost => "copie perdue : elles ne sont pas sauvegardées".to_owned(),
            Outcome::NoBackup => "ÉCHEC : aucune sauvegarde au second emplacement".to_owned(),
            Outcome::Failed(error) => format!("ÉCHEC : {error}"),
        };
        println!("{}\n    {outcome}", tenant.name);
    }
    let failed =
        |one: &&backups::Rebuilt| matches!(one.outcome, Outcome::NoBackup | Outcome::Failed(_));
    rebuilt.iter().filter(failed).count()
}

/// Returns how many are not up to date.
async fn show_tenants(db: &Db, only: Option<Uuid>) -> anyhow::Result<usize> {
    let mut tenants = crm_kernel::tenant_upgrades(db).await?;
    tenants.retain(|tenant| only.is_none_or(|only| tenant.id == only));
    for tenant in &tenants {
        let version = match tenant.done {
            Some(done) => format!("version {done} sur {}", tenant.expected),
            None => "ne répond pas".into(),
        };
        println!(
            "{}  {}\n    {} sur {}, {version}",
            tenant.id, tenant.name, tenant.database, tenant.server
        );
        if let Some(error) = &tenant.error {
            println!("    échec : {error}");
        }
    }
    Ok(tenants.iter().filter(|t| !t.is_up_to_date()).count())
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
