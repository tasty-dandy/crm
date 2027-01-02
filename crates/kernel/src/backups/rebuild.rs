//! Makes the whole CRM again on a new machine, from what is in the second place of the
//! backups: the system database first, that knows the tenants, then the database of each one.
//! Nobody is to be using the CRM meanwhile.
//!
//! It can be done again until it is over: a database that is there is never touched.

use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use sqlx::postgres::PgConnectOptions;
use sqlx::{PgPool, Row as _};
use uuid::Uuid;

use super::key::{Check, Lost};
use super::report_tool;
use super::storage::{self, Problem, Storage, StorageLogin};
use crate::auth;
use crate::environments::{close_copy, tools, versions};
use crate::outside::Http;
use crate::services::ServiceFailure;
use crate::{Context, Db, Error, Permission, Registry, Result, SecretKey, events, files, people};

/// What became of a tenant.
pub struct Rebuilt {
    pub name: String,
    pub outcome: Outcome,
}

pub enum Outcome {
    /// As it was then.
    Restored(DateTime<Utc>),
    /// On another server, for instance.
    StillThere,
    /// Copies are never saved: it is given up.
    CopyLost,
    /// No backup of it is in the second place.
    NoBackup,
    Failed(Trouble),
}

pub struct Done {
    pub tenants: Vec<Rebuilt>,
    /// Nothing that is encrypted came back, so nothing tells whether the key is the right one.
    pub unchecked_key: bool,
    /// What has to be typed again: the key does not open it.
    pub lost: Vec<Lost>,
}

/// Why it stops. These texts are for whoever runs the command.
#[derive(Debug, thiserror::Error)]
pub enum Trouble {
    #[error(
        "cette adresse de stockage n'est pas permise. Il faut une adresse en https. Si le stockage \
         est sur le réseau interne, ajouter --allow-private-network"
    )]
    NotAllowed,
    #[error("{}", told(.0))]
    Storage(ServiceFailure),
    #[error(
        "aucune sauvegarde de la base système dans cet espace. Vérifier --bucket : c'est sans \
         doute un autre espace, ou un CRM qui n'y a encore rien envoyé"
    )]
    NoSystemBackup,
    #[error(
        "les sauvegardes de cet espace ne sont pas celles du CRM qui est dans cette base. Vérifier \
         --bucket et DATABASE_URL"
    )]
    AnotherCrm,
    #[error(
        "CRM_SECRET_KEY n'est pas la clé d'avant : elle n'ouvre aucun des secrets de la \
         sauvegarde. Aucune entreprise n'a été remise. Mettre l'ancienne clé, puis relancer la \
         même commande. Si elle est vraiment perdue, ajouter --secret-key-lost : les données \
         reviennent, et la commande dit ce qu'il faut saisir de nouveau"
    )]
    WrongKey,
    #[error(
        "le mot de passe de son serveur de bases est illisible avec cette CRM_SECRET_KEY. Démarrer \
         le CRM, le saisir de nouveau dans Administration › Serveurs de bases. Si l'entreprise ne \
         revient pas, arrêter le CRM et relancer cette commande"
    )]
    ServerClosed,
    #[error("le serveur de bases ne répond pas")]
    ServerSilent,
    #[error("erreur imprévue : {0:?}")]
    Other(Error),
}

fn told(failure: &ServiceFailure) -> String {
    match failure {
        ServiceFailure::ServiceSilent => "le stockage ne répond pas. L'adresse donnée avec \
             --storage est sans doute fausse, ou cette machine n'a pas accès au réseau"
            .to_owned(),
        ServiceFailure::ServiceNotPublic => "l'adresse donnée avec --storage mène au réseau \
             interne. Si c'est voulu, ajouter --allow-private-network"
            .to_owned(),
        ServiceFailure::ServiceKeyRefused => "le stockage refuse la clé. --key-id ou \
             CRM_STORAGE_SECRET est faux, ou cette clé n'a pas le droit de lire cet espace"
            .to_owned(),
        ServiceFailure::ServiceRefuses { status: 404 } => "le stockage ne connaît pas cet espace. \
             Le nom donné avec --bucket est sans doute faux"
            .to_owned(),
        ServiceFailure::ServiceRefuses { status } if (300..500).contains(status) => format!(
            "le stockage refuse la demande (code {status}). L'adresse --storage ou la région \
             --region est sans doute fausse"
        ),
        ServiceFailure::ServiceRefuses { status } => {
            format!("le stockage est en panne (code {status}). Relancer la même commande plus tard")
        }
        _ => "le stockage ne répond pas au format S3, ou une sauvegarde y est abîmée. Vérifier \
             l'adresse donnée avec --storage"
            .to_owned(),
    }
}

impl From<Error> for Trouble {
    fn from(error: Error) -> Self {
        match auth::Failure::of(&error) {
            auth::Failure::Unreachable => Self::ServerSilent,
            auth::Failure::Unexpected => Self::Other(error),
        }
    }
}

impl From<sqlx::Error> for Trouble {
    fn from(error: sqlx::Error) -> Self {
        Error::from(error).into()
    }
}

impl From<Problem> for Trouble {
    fn from(problem: Problem) -> Self {
        match problem {
            Problem::Storage(failure) => Self::Storage(failure),
            Problem::Here(error) => error.into(),
        }
    }
}

type Answer<T> = std::result::Result<T, Trouble>;

/// Someone runs it, and says how.
pub struct Choices {
    /// The storage may be on an internal network.
    pub private_network: bool,
    /// Goes on with another key than the one of before.
    pub key_lost: bool,
}

pub async fn rebuild(
    registry: &Registry,
    system: PgPool,
    secret_key: Option<SecretKey>,
    login: &StorageLogin,
    choices: Choices,
) -> Answer<Done> {
    let http = Http::within(choices.private_network, super::LIMITS)
        .map_err(|error| Error::Internal(error.to_string()))?;
    if !http.allows(&login.address) {
        return Err(Trouble::NotAllowed);
    }
    let storage = Storage::new(login)?;
    let new = is_empty(&system).await?;
    if new {
        restore_system(registry, &system, &storage, &http).await?;
    }
    let db = registry
        .open(system, secret_key)
        .await
        .map_err(|error| Error::Internal(error.to_string()))?;
    let crm: Uuid = sqlx::query_scalar("SELECT crm_id FROM system.backup_settings")
        .fetch_one(db.system())
        .await?;
    if storage.owner(&http).await? != Some(crm) {
        return Err(Trouble::AnotherCrm);
    }
    // That of a new CRM may be there, with nothing in it. Before the key is looked at: the next
    // time, nothing tells that one from the right one.
    if new || report_tool::is_missing(&db).await? {
        let folder = registry.backups().join(super::place(None));
        let place = last_of_system(&folder, &storage, &http).await?;
        report_tool::restore(&db, &place).await?;
    }
    // Later, the CRM would work and no longer send its backups: now is the time to tell.
    let key = Check::of(&db).await?;
    if key.is_wrong() && !choices.key_lost {
        return Err(Trouble::WrongKey);
    }
    adopt(&db, &storage, &http, login).await?;
    let tenants: Vec<(Uuid, String, Option<Uuid>)> = sqlx::query_as(
        "SELECT id, name, production_id FROM system.tenants
         WHERE state = 'open' ORDER BY production_id IS NOT NULL, lower(name)",
    )
    .fetch_all(db.system())
    .await?;
    files::fetch_all(&db, &storage, &http, None).await?;
    let mut done = Vec::new();
    for (id, name, production) in tenants {
        let outcome = rebuild_tenant(&db, &storage, &http, &key, id, production).await;
        done.push(Rebuilt {
            name,
            outcome: outcome.unwrap_or_else(Outcome::Failed),
        });
    }
    Ok(Done {
        tenants: done,
        unchecked_key: !key.opened && key.lost.is_empty(),
        lost: key.lost,
    })
}

/// The backup that gave the system database is not in that database, nor are those of an
/// earlier new machine: unknown, they would stay in the second place for ever. The other way
/// round, it knows some that expired since.
async fn adopt(db: &Db, storage: &Storage, http: &Http, login: &StorageLogin) -> Answer<()> {
    let place = storage::row(db)
        .await?
        .filter(|row| row.address == login.address.as_str() && row.bucket == login.bucket)
        .map(|row| row.place_id);
    let there = storage.all(http, "system/").await?;
    for id in &there {
        let here = super::path(db, None, *id);
        let Some(made_at) = super::moment_of(*id) else {
            continue;
        };
        if place.is_none() && !here.is_dir() {
            continue;
        }
        sqlx::query(
            "INSERT INTO system.backups (id, nightly, made_at, bytes, sent_to)
             VALUES ($1, true, $2, $3, $4) ON CONFLICT (id) DO NOTHING",
        )
        .bind(id)
        .bind(made_at)
        .bind(tools::size_of(&here).and_then(|bytes| i64::try_from(bytes).ok()))
        .bind(place)
        .execute(db.system())
        .await?;
    }
    let Some(place) = place else {
        return Ok(());
    };
    let gone: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM system.backups WHERE tenant_id IS NULL AND expired_at IS NULL
             AND sent_to = $1 AND id <> ALL ($2)",
    )
    .bind(place)
    .bind(&there)
    .fetch_all(db.system())
    .await?;
    for id in gone {
        if !super::path(db, None, id).is_dir() {
            sqlx::query(
                "UPDATE system.backups SET expired_at = now(), removed_at = now() WHERE id = $1",
            )
            .bind(id)
            .execute(db.system())
            .await?;
        }
    }
    Ok(())
}

/// Whether nobody ever used this system database: the program may just have made its tables.
async fn is_empty(system: &PgPool) -> Result<bool> {
    let made: bool = sqlx::query_scalar("SELECT to_regclass('system.tenants') IS NOT NULL")
        .fetch_one(system)
        .await?;
    if !made {
        return Ok(true);
    }
    let used = "SELECT EXISTS (SELECT FROM system.tenants) OR EXISTS (SELECT FROM system.users)";
    Ok(!sqlx::query(used)
        .fetch_one(system)
        .await?
        .try_get::<bool, _>(0)?)
}

/// Brings the last backup of the system database here, in this folder, and says where.
async fn last_of_system(folder: &Path, storage: &Storage, http: &Http) -> Answer<PathBuf> {
    let latest = storage.all(http, "system/").await?.into_iter().max();
    let id = latest.ok_or(Trouble::NoSystemBackup)?;
    let place = folder.join(id.to_string());
    if !place.is_dir() {
        storage.fetch(http, &super::name(None, id), &place).await?;
    }
    Ok(place)
}

async fn restore_system(
    registry: &Registry,
    system: &PgPool,
    storage: &Storage,
    http: &Http,
) -> Answer<()> {
    let folder = registry.backups().join(super::place(None));
    let place = last_of_system(&folder, storage, http).await?;
    let clear = "DROP SCHEMA IF EXISTS system CASCADE";
    sqlx::raw_sql(clear).execute(system).await?;
    let options = PgConnectOptions::clone(&system.connect_options());
    let restored = tools::restore(&place, &options).await;
    if restored.is_err() {
        // Half of it would look like a CRM in use.
        sqlx::raw_sql(clear).execute(system).await?;
    }
    Ok(restored?)
}

async fn rebuild_tenant(
    db: &Db,
    storage: &Storage,
    http: &Http,
    key: &Check,
    id: Uuid,
    production: Option<Uuid>,
) -> Answer<Outcome> {
    let address = auth::address_of(db, id).await?;
    if key.servers.contains(&address.server.id) {
        return Err(Trouble::ServerClosed);
    }
    let mut server = db.enter(&address.server).await?;
    if auth::database_exists(&mut server, &address.database).await? {
        // Refused if it is that of something else.
        db.knock(id).await?;
        return Ok(Outcome::StillThere);
    }
    if let Some(production) = production {
        let ctx = Context::unrestricted(production, "system:rebuild");
        let mut tx = db.begin_system(&ctx, Permission::Admin).await?;
        versions::lock(&mut tx).await?;
        close_copy(&mut tx, id).await?;
        tx.commit().await?;
        return Ok(Outcome::CopyLost);
    }
    let known: Vec<(Uuid, DateTime<Utc>, Option<Uuid>)> = sqlx::query_as(
        "SELECT id, made_at, version_id FROM system.backups
         WHERE tenant_id = $1 AND expired_at IS NULL ORDER BY made_at DESC",
    )
    .bind(id)
    .fetch_all(db.system())
    .await?;
    let mut found = None;
    for (backup, made_at, version) in known {
        let place = super::path(db, Some(id), backup);
        let name = super::name(Some(id), backup);
        if place.is_dir() || storage.fetch(http, &name, &place).await? {
            found = Some((place, made_at, version));
            break;
        }
    }
    let Some((place, made_at, version)) = found else {
        return Ok(Outcome::NoBackup);
    };
    auth::make_again(db, id, &address, &mut server).await?;
    let restored = async {
        let options = db.options(&address)?;
        tools::restore(&place, &options).await?;
        let pool = db.connect(&address)?;
        // It may have been saved while its records waited.
        let resumed = sqlx::query("UPDATE kernel.settings_lock SET update_id = NULL")
            .execute(&pool)
            .await;
        pool.close().await;
        resumed?;
        db.knock(id).await?;
        // The system database may be more recent than this backup.
        let ctx = Context::unrestricted(id, "system:rebuild");
        let mut tx = db.begin(&ctx, Permission::Admin).await?;
        people::redo(db, &mut tx).await?;
        tx.commit().await?;
        // Nobody reads there what had to go since.
        let pool = db.connect(&address)?;
        let cleaned = events::clean(db, &ctx, &pool).await;
        pool.close().await;
        cleaned
    };
    let restored: Result<()> = restored.await;
    if let Err(error) = restored {
        auth::drop_again(db, id, &address, &mut server).await?;
        return Err(error.into());
    }
    if let Some(version) = version {
        let ctx = Context::unrestricted(id, "system:rebuild");
        let mut tx = db.begin_system(&ctx, Permission::Admin).await?;
        versions::give(&mut tx, id, version).await?;
        tx.commit().await?;
    }
    files::fetch_all(db, storage, http, Some(id)).await?;
    files::settle(db, id).await?;
    Ok(Outcome::Restored(made_at))
}
