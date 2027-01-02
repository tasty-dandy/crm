//! Two kinds of databases: the system one, common to all tenants, and one for
//! each tenant. Only the kernel reads the first; modules only see the second.

use std::collections::HashMap;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crm_scripts::Runner;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions, PgSslMode};
use sqlx::{Connection, PgConnection, PgPool, Postgres, Transaction};
use tokio::sync::Semaphore;
use uuid::Uuid;

use crate::acts::Acts;
use crate::auth::{Calls, ReportTool};
use crate::connections::{Door, PER_TENANT, Room, Seat};
use crate::environments::{self, Settings};
use crate::events::{self, Catalogue, Listener, Looks};
use crate::module::is_reserved;
use crate::own::{self, OwnObject, OwnPart};
use crate::people::{self, Anonymised};
use crate::records::RecordType;
use crate::screens::ScreenType;
use crate::structure::{self, Block};
use crate::timezone::Located;
use crate::view_reads::{self, Noted};
use crate::{
    Context, Error, Permission, Reason, RegistryError, Result, SecretKey, files, migrate, numbers,
};

/// An unused connection is closed after this time.
const IDLE: Duration = Duration::from_secs(10);
/// Those that run next to this one.
pub(crate) struct Programs {
    pub scripts: Arc<Runner>,
    pub report_tool: Option<ReportTool>,
}

/// How the databases of tenants are entered.
#[derive(Clone, Copy)]
pub(crate) struct Sharing {
    /// Most connections to one server.
    pub most: u32,
    /// Longest wait for a transaction.
    pub patience: Duration,
}

impl Default for Sharing {
    fn default() -> Self {
        Self {
            most: 50,
            patience: Duration::from_secs(5),
        }
    }
}

/// A database that could not be opened is left alone for this time, so that
/// callers do not all wait for it.
const REST: Duration = Duration::from_secs(5);
/// The same after a failed upgrade: it may be a long work.
const UPGRADE_REST: Duration = Duration::from_secs(60);
/// Database that every server has: the way in, before that of a tenant is there.
pub(crate) const ENTRY: &str = "postgres";
/// Longest wait for a server to let in.
const ANSWER: Duration = Duration::from_secs(5);
/// Tenants made at the same time by this program: each one keeps a connection
/// to the system database, that others need.
const MAX_CREATIONS: usize = 3;

/// Database handle given to modules. It only opens transactions in the
/// database of a tenant, so a module cannot reach that of another by accident.
#[derive(Clone)]
pub struct Db(Arc<Inner>);

struct Inner {
    system: PgPool,
    secret_key: Option<SecretKey>,
    content: Content,
    tenants: Mutex<HashMap<Uuid, Arc<tokio::sync::Mutex<Access>>>>,
    /// By server.
    rooms: Mutex<HashMap<Uuid, Arc<Room>>>,
    sharing: Sharing,
    calls: Calls,
    noted: Noted,
    looks: Arc<Looks>,
    creations: Semaphore,
    folders: Folders,
    scripts: Arc<Runner>,
    report_tool: Option<ReportTool>,
}

/// What the installed modules put in the database of each tenant.
pub(crate) struct Content {
    pub settings: Settings,
    pub records: Arc<[RecordType]>,
    pub screens: Arc<[ScreenType]>,
    pub listeners: Vec<Arc<dyn Listener>>,
    pub structure: Arc<structure::View>,
    pub catalogue: Catalogue,
}

/// Where the database of a tenant is.
#[derive(Clone, PartialEq, Eq, sqlx::FromRow)]
pub(crate) struct Address {
    #[sqlx(flatten)]
    pub server: Server,
    pub database: String,
}

/// What it takes to enter the database of a tenant.
#[derive(sqlx::FromRow)]
struct Place {
    #[sqlx(flatten)]
    address: Address,
    upgrade_failed: bool,
}

/// A server that holds databases of tenants. All but its id is `None` for that
/// of the system database, which is reached in the same way.
#[derive(Clone, PartialEq, Eq, sqlx::FromRow)]
pub(crate) struct Server {
    #[sqlx(rename = "server_id")]
    pub id: Uuid,
    pub host: Option<String>,
    pub port: Option<i32>,
    pub username: Option<String>,
    /// Encrypted.
    pub password: Option<Vec<u8>>,
}

/// How to enter another server than that of the system database.
#[derive(Clone)]
pub(crate) struct Login {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: String,
}

impl Login {
    /// Data of companies only cross the network encrypted.
    pub fn options(&self) -> PgConnectOptions {
        let same_machine = self.host == "localhost"
            || (self.host.parse::<IpAddr>()).is_ok_and(|address| address.is_loopback());
        PgConnectOptions::new_without_pgpass()
            .host(&self.host)
            .port(self.port)
            .username(&self.username)
            .password(&self.password)
            .ssl_mode(if same_machine {
                PgSslMode::Prefer
            } else {
                PgSslMode::Require
            })
    }
}

/// State of the connections to the database of a tenant.
#[derive(Default)]
enum Access {
    #[default]
    Closed,
    Open {
        address: Address,
        door: Door,
    },
    Failed {
        address: Address,
        until: Instant,
        /// By its upgrade, which is written in the system database.
        upgrade: bool,
    },
}

/// What is kept on the disk.
#[derive(Clone)]
pub(crate) struct Folders {
    pub backups: PathBuf,
    /// Those of the records.
    pub files: PathBuf,
}

impl Db {
    pub(crate) fn new(
        system: PgPool,
        secret_key: Option<SecretKey>,
        folders: Folders,
        sharing: Sharing,
        calls: Calls,
        programs: Programs,
        content: Content,
    ) -> Self {
        Self(Arc::new(Inner {
            system,
            secret_key,
            content,
            tenants: Mutex::default(),
            rooms: Mutex::default(),
            sharing,
            calls,
            noted: Noted::default(),
            looks: Arc::default(),
            creations: Semaphore::new(MAX_CREATIONS),
            folders,
            scripts: programs.scripts,
            report_tool: programs.report_tool,
        }))
    }

    /// The system database, without any tenant.
    pub(crate) fn system(&self) -> &PgPool {
        &self.0.system
    }

    /// What people make reports with, if it is there.
    pub(crate) fn report_tool(&self) -> Option<&ReportTool> {
        self.0.report_tool.as_ref()
    }

    /// The views that programs read lately.
    pub(crate) fn noted(&self) -> &Noted {
        &self.0.noted
    }

    /// Those that the connections of the tenants make.
    pub(crate) fn calls(&self) -> &Calls {
        &self.0.calls
    }

    /// What encrypts the passwords of the other servers.
    pub(crate) fn secret_key(&self) -> Result<&SecretKey> {
        let key = self.0.secret_key.as_ref();
        key.ok_or_else(|| Error::conflict(Reason::NoSecretKey))
    }

    /// Something that only this program can read again, and only for the same `id`: what it
    /// gives to someone outside who has to bring it back untouched.
    pub fn seal(&self, id: Uuid, text: &str) -> Result<String> {
        Ok(hex::encode(self.secret_key()?.encrypt(id, text)?))
    }

    /// What was sealed for this `id`. `None` for anything else.
    pub fn unseal(&self, id: Uuid, sealed: &str) -> Result<Option<String>> {
        let key = self.secret_key()?;
        let bytes = hex::decode(sealed).ok();
        Ok(bytes.and_then(|bytes| key.decrypt(id, &bytes).ok()))
    }

    /// Those of the installed modules.
    pub(crate) fn settings(&self) -> &Settings {
        &self.0.content.settings
    }

    /// The modules of the program, as people know them.
    pub fn blocks(&self) -> Vec<Block> {
        self.settings().blocks()
    }

    /// Whether the program keeps this name for itself: no module of a tenant can
    /// have it.
    pub fn is_reserved(&self, name: &str) -> bool {
        let modules = self.settings().modules();
        is_reserved(name)
            || modules.iter().any(|module| module.name() == name)
            || self.blocks().iter().any(|block| block.key == name)
    }

    /// What runs the scripts of the tenants: no transaction is to be open meanwhile.
    pub fn scripts(&self) -> &Runner {
        &self.0.scripts
    }

    /// When to look for events to handle.
    pub(crate) fn looks(&self) -> &Looks {
        &self.0.looks
    }

    /// Folder of the backups of the databases.
    pub(crate) fn backups(&self) -> &Path {
        &self.0.folders.backups
    }

    /// Folder of the files of the records: see [`crate::files`].
    pub(crate) fn files(&self) -> &Path {
        &self.0.folders.files
    }

    /// A place to take before making a tenant, or changing its settings.
    pub(crate) fn creations(&self) -> &Semaphore {
        &self.0.creations
    }

    /// Opens a transaction in the database of the tenant, provided the caller
    /// holds the permission. Asking for it here means that no handler can
    /// forget to check.
    pub async fn begin(&self, ctx: &Context, permission: Permission) -> Result<TenantTx> {
        ctx.require(permission)?;
        let tenant_id = ctx.tenant_id;
        let begun = async {
            let door = self.enter_tenant(tenant_id, false).await?;
            let (tx, seat) = door.begin().await.map_err(|error| {
                tracing::error!(%error, %tenant_id, "the database of a tenant cannot be reached");
                Error::Unavailable
            })?;
            self.dress(tx, Some(seat), ctx).await
        };
        // Whoever asks only waits for a while: a long upgrade goes on without
        // them, and there may be no connection left for now.
        let begun = tokio::time::timeout(self.0.sharing.patience, begun).await;
        let (tx, owner) = begun.unwrap_or_else(|_| {
            tracing::warn!(%tenant_id, "no connection to the database of a tenant in time");
            Err(Error::Unavailable)
        })?;
        check_owner(tenant_id, owner)?;
        Ok(tx)
    }

    /// Opens a transaction that is never saved, to see what a message of this sender would
    /// do, for someone who holds the permission. It has every right, as the sender does: what
    /// it reads is not for that person. It soon gives up rather than wait for the others, or
    /// keep them waiting.
    pub async fn begin_trial(
        &self,
        ctx: &Context,
        permission: Permission,
        sender: &str,
    ) -> Result<TenantTx> {
        ctx.require(permission)?;
        let sender = Context::unrestricted(ctx.tenant_id, format!("sender:{sender}"));
        let mut tx = self.begin(&sender, Permission::Admin).await?;
        tx.trial = true;
        tx.numbers = false;
        sqlx::query(
            "SELECT set_config('lock_timeout', '2s', true),
                    set_config('statement_timeout', '5s', true)",
        )
        .execute(tx.conn())
        .await?;
        Ok(tx)
    }

    /// Checks that the database of a tenant answers, for the work that nobody
    /// waits for. Such work only takes a part of the connections of a server.
    pub(crate) async fn knock(&self, tenant_id: Uuid) -> Result<()> {
        let place = self.place(tenant_id).await?.ok_or(Error::NotFound)?;
        let room = self.room(&place.address.server);
        let _turn = room.background.acquire().await.expect("never closed");
        let context = Context::unrestricted(tenant_id, events::SYSTEM);
        self.begin(&context, Permission::Admin).await?;
        Ok(())
    }

    /// Opens a transaction in a database that is not in use yet, and tells to
    /// which tenant it belongs.
    pub(crate) async fn start(
        &self,
        pool: &PgPool,
        ctx: &Context,
    ) -> Result<(TenantTx, Option<Uuid>)> {
        let tx = pool.begin().await.map_err(|error| {
            tracing::error!(%error, tenant_id = %ctx.tenant_id, "a database cannot be reached");
            Error::Unavailable
        })?;
        self.dress(tx, None, ctx).await
    }

    async fn dress(
        &self,
        mut tx: Transaction<'static, Postgres>,
        seat: Option<Seat>,
        ctx: &Context,
    ) -> Result<(TenantTx, Option<Uuid>)> {
        // `true` limits the settings to this transaction: nothing leaks to the
        // next user of the pooled connection. The operation and the actor are
        // written by the database next to each change.
        let owner: Option<Uuid> = sqlx::query_scalar(
            "SELECT (SELECT id FROM kernel.settings)
             FROM set_config('app.operation_id', $1, true) operation,
                  set_config('app.actor', $2, true) actor,
                  set_config('app.connection_id', $3, true) connection",
        )
        .bind(Uuid::now_v7().to_string())
        .bind(&ctx.actor)
        .bind(ctx.connection.map(|id| id.to_string()).unwrap_or_default())
        .fetch_one(&mut *tx)
        .await?;
        let tx = TenantTx {
            tx,
            _seat: seat,
            ctx: ctx.clone(),
            system: self.0.system.clone(),
            looks: self.0.looks.clone(),
            db: self.clone(),
            trial: false,
            numbers: true,
            anonymised: Vec::new(),
            erased_files: Vec::new(),
            acts: Acts::default(),
        };
        Ok((tx, owner))
    }

    fn room(&self, server: &Server) -> Arc<Room> {
        let mut rooms = self.0.rooms.lock().expect("never poisoned");
        let room = rooms.entry(server.id).or_insert_with(|| {
            let system = match server.host {
                // The system database is on this one.
                None => self.0.system.options().get_max_connections(),
                Some(_) => 0,
            };
            let left = self.0.sharing.most.saturating_sub(system);
            Room::new(usize::try_from(left).unwrap_or(usize::MAX))
        });
        room.clone()
    }

    /// Opens a transaction in the system database, that only sees the rows of
    /// the tenant.
    pub(crate) async fn begin_system(
        &self,
        ctx: &Context,
        permission: Permission,
    ) -> Result<SystemTx> {
        ctx.require(permission)?;
        let mut tx = self.0.system.begin().await?;
        sqlx::query(
            "SELECT set_config('app.tenant_id', $1, true),
                    set_config('app.operation_id', $2, true),
                    set_config('app.actor', $3, true),
                    set_config('app.connection_id', $4, true)",
        )
        .bind(ctx.tenant_id.to_string())
        .bind(Uuid::now_v7().to_string())
        .bind(&ctx.actor)
        .bind(ctx.connection.map(|id| id.to_string()).unwrap_or_default())
        .execute(&mut *tx)
        .await?;
        Ok(SystemTx {
            tx,
            tenant_id: ctx.tenant_id,
        })
    }

    /// Tenants that can be entered.
    pub(crate) async fn open_tenants(&self) -> Result<Vec<Uuid>> {
        Ok(
            sqlx::query_scalar("SELECT id FROM system.tenants WHERE state = 'open' ORDER BY id")
                .fetch_all(self.system())
                .await?,
        )
    }

    /// Closes the connections to the database of a tenant that nobody enters any
    /// more.
    pub(crate) fn forget(&self, tenant_id: Uuid) {
        let access = {
            let mut tenants = self.0.tenants.lock().expect("never poisoned");
            tenants.remove(&tenant_id)
        };
        let Some(access) = access else { return };
        tokio::spawn(async move {
            if let Access::Open { door, .. } = &*access.lock().await {
                door.pool().close().await;
            }
        });
    }

    /// `again` tries even if it just failed.
    pub(crate) async fn enter_tenant(&self, tenant_id: Uuid, again: bool) -> Result<Door> {
        let Place {
            address,
            upgrade_failed,
        } = self.place(tenant_id).await?.ok_or(Error::NotFound)?;
        let access = {
            let mut tenants = self.0.tenants.lock().expect("never poisoned");
            tenants.entry(tenant_id).or_default().clone()
        };
        // Those who come while it opens wait for the result.
        let mut access = access.lock_owned().await;
        match &*access {
            Access::Open {
                address: known,
                door,
            } if *known == address => return Ok(door.clone()),
            Access::Failed {
                address: known,
                until,
                upgrade,
            } if *known == address
                && *until > Instant::now()
                && !again
                // Another program may have done it since.
                && (!upgrade || upgrade_failed) =>
            {
                return Err(Error::Unavailable);
            }
            _ => {}
        }
        let db = self.clone();
        let opening = async move {
            let opened = db.open(tenant_id, &address).await;
            let upgrade = matches!(opened, Err(OpenError::Prepare(_)));
            db.note_upgrade(tenant_id, &opened).await;
            let former = std::mem::replace(
                &mut *access,
                match &opened {
                    Ok(door) => Access::Open {
                        address,
                        door: door.clone(),
                    },
                    Err(_) => Access::Failed {
                        address,
                        until: Instant::now() + if upgrade { UPGRADE_REST } else { REST },
                        upgrade,
                    },
                },
            );
            if let Access::Open { door, .. } = former {
                // Lets the transactions in progress finish.
                tokio::spawn(async move { door.pool().close().await });
            }
            opened.map_err(|error| {
                tracing::error!(%error, %tenant_id, "the database of a tenant cannot be opened");
                Error::Unavailable
            })
        };
        // On its own, for it to finish even if the one who asked leaves.
        (tokio::spawn(opening).await)
            .unwrap_or_else(|error| Err(Error::Internal(error.to_string())))
    }

    /// Where the database of a tenant that can be entered is.
    pub(crate) async fn address_of(&self, tenant_id: Uuid) -> Result<Address> {
        let place = self.place(tenant_id).await?;
        Ok(place.ok_or(Error::NotFound)?.address)
    }

    /// The only one that reads where the database of a tenant is.
    async fn place(&self, tenant_id: Uuid) -> Result<Option<Place>> {
        Ok(sqlx::query_as(
            "SELECT t.server_id, s.host, s.port, s.username, s.password,
                    t.database_name AS database,
                    EXISTS (SELECT FROM system.failed_upgrades f WHERE f.tenant_id = t.id)
                        AS upgrade_failed
             FROM system.tenants t JOIN system.servers s ON s.id = t.server_id
             WHERE t.id = $1 AND t.state = 'open'",
        )
        .bind(tenant_id)
        .fetch_optional(self.system())
        .await?)
    }

    /// Tells the other programs, and the people who look after the CRM.
    async fn note_upgrade(&self, tenant_id: Uuid, opened: &std::result::Result<Door, OpenError>) {
        let query = match opened {
            Ok(_) => sqlx::query("DELETE FROM system.failed_upgrades WHERE tenant_id = $1")
                .bind(tenant_id),
            Err(OpenError::Prepare(error)) => sqlx::query(
                "INSERT INTO system.failed_upgrades (tenant_id, error) VALUES ($1, $2)
                 ON CONFLICT (tenant_id) DO UPDATE SET error = $2, failed_at = now()",
            )
            .bind(tenant_id)
            .bind(error.to_string()),
            Err(_) => return,
        };
        if let Err(error) = query.execute(self.system()).await {
            tracing::error!(%error, %tenant_id, "the state of an upgrade is not saved");
        }
    }

    /// Connects to the database of a tenant and brings it up to date.
    async fn open(
        &self,
        tenant_id: Uuid,
        address: &Address,
    ) -> std::result::Result<Door, OpenError> {
        let pool = self.connect(address).map_err(OpenError::Login)?;
        let door = self.room(&address.server).door(pool);
        match self.bring_up_to_date(tenant_id, &door).await {
            Ok(()) => Ok(door),
            Err(error) => {
                door.pool().close().await;
                Err(error)
            }
        }
    }

    async fn bring_up_to_date(
        &self,
        tenant_id: Uuid,
        door: &Door,
    ) -> std::result::Result<(), OpenError> {
        let mut kept = door.acquire().await?;
        let ready: bool = sqlx::query_scalar(
            "SELECT to_regclass('kernel.settings') IS NOT NULL
                 AND to_regclass('kernel.migrations') IS NOT NULL",
        )
        .fetch_one(&mut *kept.connection)
        .await?;
        let (owner, done): (Option<Uuid>, i64) = if ready {
            sqlx::query_as(
                "SELECT (SELECT id FROM kernel.settings),
                        (SELECT count(*) FROM kernel.migrations)",
            )
            .fetch_one(&mut *kept.connection)
            .await?
        } else {
            (None, 0)
        };
        // Before anything is written there.
        if owner != Some(tenant_id) {
            return Err(OpenError::OtherTenant(owner));
        }
        // Those that have nothing to change do not wait for the others.
        let steps = migrate::tenant_steps(self.0.content.settings.modules());
        if usize::try_from(done).is_ok_and(|done| done >= steps) {
            return Ok(self.prepare(&mut kept.connection).await?);
        }
        drop(kept);
        let upgrades = &door.room().upgrades;
        let _turn = upgrades.acquire().await.expect("never closed");
        let mut kept = door.acquire().await?;
        Ok(self.prepare(&mut kept.connection).await?)
    }

    pub(crate) fn connect(&self, address: &Address) -> Result<PgPool> {
        let options = self.options(address)?;
        Ok(PgPoolOptions::new()
            .max_connections(PER_TENANT)
            .min_connections(0)
            .idle_timeout(IDLE)
            .acquire_timeout(self.0.sharing.patience)
            .connect_lazy_with(options))
    }

    pub(crate) fn options(&self, address: &Address) -> Result<PgConnectOptions> {
        let options = match self.login(&address.server)? {
            Some(login) => login.options(),
            None => PgConnectOptions::clone(&self.0.system.connect_options()),
        };
        Ok(options.database(&address.database))
    }

    /// Enters the server itself, to make or drop databases.
    pub(crate) async fn enter(&self, server: &Server) -> Result<PgConnection> {
        let options = match self.login(server)? {
            Some(login) => login.options().database(ENTRY),
            None => PgConnectOptions::clone(&self.0.system.connect_options()),
        };
        reach(&options).await
    }

    /// `None` for the server of the system database.
    pub(crate) fn login(&self, server: &Server) -> Result<Option<Login>> {
        let Server {
            id,
            host: Some(host),
            port: Some(port),
            username: Some(username),
            password: Some(password),
        } = server
        else {
            return Ok(None);
        };
        Ok(Some(Login {
            host: host.clone(),
            port: u16::try_from(*port).unwrap_or_default(),
            username: username.clone(),
            password: self.secret_key()?.decrypt(*id, password)?,
        }))
    }

    /// Brings the database of a tenant up to date, and tells it which modules
    /// listen to events.
    pub(crate) async fn prepare(
        &self,
        database: &mut PgConnection,
    ) -> std::result::Result<(), RegistryError> {
        let content = &self.0.content;
        migrate::tenant(database, content.settings.modules()).await?;
        Ok(events::register(database, &content.listeners).await?)
    }
}

/// A pool tries for long, and does not tell what prevents it.
pub(crate) async fn reach(options: &PgConnectOptions) -> Result<PgConnection> {
    let connection = PgConnection::connect_with(options);
    Ok(tokio::time::timeout(ANSWER, connection)
        .await
        .map_err(|_| Error::Unavailable)??)
}

#[derive(Debug, thiserror::Error)]
enum OpenError {
    #[error("no way to enter its server: {0}")]
    Login(Error),
    /// The address is wrong, or the database was swapped.
    #[error("it is not the database of this tenant, but of {0:?}")]
    OtherTenant(Option<Uuid>),
    #[error(transparent)]
    Prepare(#[from] RegistryError),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

fn check_owner(tenant_id: Uuid, owner: Option<Uuid>) -> Result<()> {
    if owner == Some(tenant_id) {
        return Ok(());
    }
    tracing::error!(%tenant_id, ?owner, "refused: this is the database of another tenant");
    Err(Error::Unavailable)
}

/// Transaction in the database of one tenant. Rolled back unless committed.
///
/// Modules pass it to one another, so that an operation spanning several
/// modules succeeds or fails as a whole.
pub struct TenantTx {
    tx: Transaction<'static, Postgres>,
    /// After the transaction, for its connection to be given back first.
    _seat: Option<Seat>,
    ctx: Context,
    /// For the reference data that the kernel checks on behalf of modules.
    pub(crate) system: PgPool,
    looks: Arc<Looks>,
    db: Db,
    /// See [`Db::begin_trial`].
    trial: bool,
    /// Whether new records get their numbers: see [`crate::numbers`].
    numbers: bool,
    /// Who is anonymised here: see [`Self::note_anonymised`].
    anonymised: Vec<Anonymised>,
    /// Those that go from the disk once this is saved: see [`crate::files`].
    erased_files: Vec<Uuid>,
    /// What was done to records so far: see [`crate::acts`].
    pub(crate) acts: Acts,
}

impl TenantTx {
    pub fn conn(&mut self) -> &mut PgConnection {
        &mut self.tx
    }

    pub fn tenant_id(&self) -> Uuid {
        self.ctx.tenant_id
    }

    /// Whether a setting was changed since the operation started.
    pub async fn changes_settings(&mut self) -> Result<bool> {
        let settings = self.settings();
        let tables: Vec<&str> = settings.tables().map(|table| table.name()).collect();
        Ok(sqlx::query_scalar(
            "SELECT EXISTS (SELECT FROM kernel.tracking
                 WHERE operation_id = kernel.current_operation() AND table_name = ANY ($1))",
        )
        .bind(tables)
        .fetch_one(self.conn())
        .await?)
    }

    /// Whoever calls this puts back the one that it gives.
    pub(crate) fn change_context(&mut self, ctx: Context) -> Context {
        std::mem::replace(&mut self.ctx, ctx)
    }

    /// Gives up after this long, rather than keep the database busy.
    pub async fn limit_time(&mut self, longest: Duration) -> Result<()> {
        sqlx::query("SELECT set_config('statement_timeout', $1, true)")
            .bind(format!("{}ms", longest.as_millis()))
            .execute(self.conn())
            .await?;
        Ok(())
    }

    /// Whoever asks.
    pub fn context(&self) -> &Context {
        &self.ctx
    }

    /// Someone else asks from now on. Gives back who did: see [`events::react`]. In the middle
    /// of a reaction, this tells what whoever did the event sees.
    pub fn asked_by(&mut self, ctx: Context) -> Context {
        std::mem::replace(&mut self.ctx, ctx)
    }

    /// Whether whoever asks has a permission, for what depends on the records
    /// that it is about.
    pub fn allows(&self, permission: Permission) -> bool {
        self.ctx.rights.allows(permission)
    }

    /// The same by its name.
    pub fn allows_named(&self, permission: &str) -> bool {
        self.ctx.rights.has(permission)
    }

    /// Every type of record, for what works with any of them: those of the
    /// installed modules, then those of the tenant.
    pub async fn records(&mut self) -> Result<Arc<[RecordType]>> {
        let own = own::all(self).await?;
        let parts = own::parts(self).await?;
        let known = &self.db.0.content.records;
        if own.is_empty() && parts.is_empty() {
            return Ok(known.clone());
        }
        let own = own.into_iter().map(OwnObject::record);
        let all = known.iter().cloned().chain(own);
        Ok(all.map(|one| own::record_with(one, &parts)).collect())
    }

    /// Every screen that a tenant arranges, in the same order.
    pub async fn screens(&mut self) -> Result<Arc<[ScreenType]>> {
        let own = own::screens(self).await?;
        let parts = own::parts(self).await?;
        let known = self.db.0.content.screens.clone();
        if own.is_empty() && parts.is_empty() {
            return Ok(known);
        }
        let records = self.records().await?;
        let all = known.iter().cloned().chain(own);
        Ok(all
            .map(|one| own::screen_with(one, &records, &parts))
            .collect())
    }

    /// How the data is arranged: the tables of the program and those of the tenant, with
    /// their fields and what links them.
    pub async fn structure(&mut self) -> Result<structure::View> {
        let own = own::all(self).await?;
        let parts = own::parts(self).await?;
        self.structure_with(&own, &parts)
    }

    /// The same with these objects and these linked tables of the tenant.
    pub fn structure_with(
        &self,
        own: &[&'static OwnObject],
        parts: &[&'static OwnPart],
    ) -> Result<structure::View> {
        let content = &self.db.0.content;
        content.structure.with(own, parts, &content.catalogue)
    }

    /// The modules of the program, as people know them.
    pub fn blocks(&self) -> Vec<Block> {
        self.db.blocks()
    }

    /// As [`Db::is_reserved`].
    pub fn is_reserved(&self, name: &str) -> bool {
        self.db.is_reserved(name)
    }

    /// The types of record that are somewhere, in all the modules.
    pub fn located(&self) -> Vec<&'static Located> {
        let settings = self.db.settings();
        let located = settings.modules().iter().flat_map(|one| one.located());
        located.collect()
    }

    /// Where it came from, for what goes on without it.
    pub fn db(&self) -> &Db {
        &self.db
    }

    pub(crate) fn settings(&self) -> Settings {
        self.db.settings().clone()
    }

    /// The people whose records are seen with this permission, or `None` for all
    /// the records, those of nobody included. Every query that finds records
    /// that have someone in charge must respect it, with [`seen`](crate::seen): a field can
    /// open a record to more people.
    pub fn owners_seen(&self, permission: Permission) -> Option<Vec<Uuid>> {
        self.ctx.sight.owners(permission).map(<[Uuid]>::to_vec)
    }

    /// Whoever anonymises someone tells it, for it to be done again after a backup is put
    /// back.
    pub fn note_anonymised(&mut self, done: Anonymised) {
        self.anonymised.push(done);
    }

    /// Whoever writes was already asked about the records that look like theirs: they are not
    /// asked again when this is saved.
    pub fn was_asked(&mut self) {
        self.ctx.is_asked = false;
    }

    /// What is done is only tried: no record gets a number.
    pub fn without_numbers(&mut self) {
        self.numbers = false;
    }

    pub fn gives_numbers(&self) -> bool {
        self.numbers
    }

    /// What these files hold goes once this is saved.
    pub(crate) fn erase_files(&mut self, ids: Vec<Uuid>) {
        self.erased_files.extend(ids);
    }

    pub async fn commit(mut self) -> Result<()> {
        if self.trial {
            return Err(Error::Internal("a trial is never saved".to_owned()));
        }
        // All that can lack a number did by now.
        numbers::check()?;
        for module in self.settings().modules() {
            module.settle(&mut self).await?;
        }
        // What was made up for someone who is anonymised looks like the others.
        if self.ctx.is_asked && self.anonymised.is_empty() {
            for module in self.settings().modules() {
                module.ask(&mut self).await?;
            }
        }
        if self.ctx.is_warned {
            view_reads::check(&mut self).await?;
        }
        // Saved first: without it, these people would come back with a backup.
        for done in &self.anonymised {
            people::remember(&self.db, &self.ctx, done).await?;
        }
        // The first change of the settings of a copy starts a batch, in the system database.
        let touched = environments::touched(&mut self).await?;
        if touched.opens {
            environments::opens_batch(&mut self).await?.commit().await?;
        }
        if let Err(error) = self.tx.commit().await {
            // Nothing was done: nothing is to be done again.
            for done in &self.anonymised {
                people::unremember(&self.db, &self.ctx, done).await?;
            }
            return Err(error.into());
        }
        self.looks.now(self.ctx.tenant_id);
        if touched.changes
            && let Err(error) = environments::settle(&self.db, &self.ctx).await
        {
            // The change is saved. The next one looks again.
            tracing::error!(
                ?error,
                "nobody looked whether anything still changes in a copy"
            );
        }
        // It is said to be gone: what remains for now goes with the next look.
        if let Err(error) = files::erase_now(&self.db, self.ctx.tenant_id, &self.erased_files).await
        {
            tracing::error!(?error, "erased files remain on the disk");
        }
        Ok(())
    }
}

/// Transaction in the system database, bound to one tenant. No transaction
/// covers both databases: an operation that needs both must be such that doing
/// it again finishes the job.
pub(crate) struct SystemTx {
    tx: Transaction<'static, Postgres>,
    tenant_id: Uuid,
}

impl SystemTx {
    pub fn conn(&mut self) -> &mut PgConnection {
        &mut self.tx
    }

    /// Goes on with the rows of another tenant: a copy and its production
    /// sometimes change together. The events of the first ones must be recorded.
    pub async fn turn_to(&mut self, tenant_id: Uuid) -> Result<()> {
        // They would no longer be seen by the checks made at the end.
        sqlx::raw_sql("SET CONSTRAINTS ALL IMMEDIATE; SET CONSTRAINTS ALL DEFERRED")
            .execute(&mut *self.tx)
            .await?;
        sqlx::query("SELECT set_config('app.tenant_id', $1, true)")
            .bind(tenant_id.to_string())
            .execute(&mut *self.tx)
            .await?;
        self.tenant_id = tenant_id;
        Ok(())
    }

    pub fn tenant_id(&self) -> Uuid {
        self.tenant_id
    }

    pub async fn commit(self) -> Result<()> {
        Ok(self.tx.commit().await?)
    }
}
